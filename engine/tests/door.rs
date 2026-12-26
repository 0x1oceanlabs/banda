//! The engine's door (ADR 0124): a real engine, its `banda devices`, and a
//! device that comes in over a WebSocket by its own key.

mod common;
#[cfg(unix)]
#[path = "door/ssh.rs"]
mod ssh;

#[cfg(unix)]
use common::CARRIES;
// A client's socket and its frames, as the kernel's tests of the door
// have them.
#[path = "../../kernel/tests/common/mod.rs"]
mod socket;

#[cfg(unix)]
use banda_kernel::devices::invited_message;
use banda_kernel::devices::{ask_message, hello_message, paired_message, welcome_message};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
#[cfg(unix)]
use ring::hmac;
use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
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

#[test]
fn the_door_gives_a_browser_the_window_s_page_and_curl_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let page = dir.path().join("page");
    std::fs::create_dir_all(page.join("assets")).unwrap();
    std::fs::write(
        page.join("index.html"),
        "<!doctype html><title>Banda</title>",
    )
    .unwrap();
    std::fs::write(page.join("assets/index-abc123.js"), "export {}").unwrap();
    let engine = Engine::start_in(dir);
    // A browser asks for a page, and gets Banda's.
    let (status, body) = get(engine.door(), "/", "Accept: text/html,*/*;q=0.8\r\n");
    assert!(status.contains("200"), "{status}");
    assert!(body.contains("<title>Banda</title>"), "{body}");
    let (status, body) = get(engine.door(), "/assets/index-abc123.js", "");
    assert!(status.contains("200"), "{status}");
    assert_eq!(body, "export {}");
    // `curl` still reads who the door is, and nothing leaves the folder.
    let (_, line) = get(engine.door(), "/", "");
    assert!(line.starts_with("Banda on "), "{line}");
    let (status, _) = get(engine.door(), "/../state/engine.json", "");
    assert!(status.contains("404"), "{status}");
    // The page stands behind the door's own roads, never over them: the
    // WebSocket and a file's bytes answer for themselves.
    let (status, _) = get(engine.door(), "/ws", "");
    assert!(
        !status.contains("404") && !status.contains("200"),
        "{status}"
    );
    let (status, body) = get(engine.door(), "/b/no-such-token", "Accept: text/html\r\n");
    assert!(!body.contains("<title>Banda</title>"), "{status} {body}");
    // The API's port, for programs on this machine, serves no page.
    let (status, body) = get(engine.port(), "/", "Accept: text/html\r\n");
    assert!(!body.contains("<title>Banda</title>"), "{status} {body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_pairs_itself_and_comes_in_at_the_door_until_it_is_removed() {
    let engine = Engine::start();
    let host_key = engine.host_key().to_owned();

    // The door says who it is to a plain GET, for a person with curl.
    let (status, line) = get(engine.door(), "/", "");
    assert!(status.contains("200"), "{status}");
    assert!(
        line.starts_with("Banda on ") && line.trim_end().ends_with(&host_key),
        "{line}"
    );

    // No device yet. Its own window pairs itself, as this machine's
    // console: by the machine's name, from Banda's window's origin.
    let listed = engine.banda(&["devices", "list"]);
    assert_eq!(listed["ok"]["host_key"], host_key.as_str());
    // The module was `devices` before it was the network (ADR 0164): a
    // window, a CLI or a machine from before still asks by that name.
    for method in ["network.list", "devices.list"] {
        let asked = engine.banda(&["call", method]);
        assert_eq!(asked["ok"]["host_key"], host_key.as_str(), "{method}");
    }
    // `banda status` says where the door is, and whose.
    let status = engine.banda(&["status"]);
    assert_eq!(status["door"], engine.running["door"]);
    assert_eq!(status["host_key"], host_key.as_str());
    assert_eq!(listed["ok"]["devices"], json!([]));
    let key = key();
    let paired = engine.banda(&["devices", "add", "--self", "--key", &public(&key)]);
    let device = &paired["ok"];
    assert_eq!(device["kind"], "desktop");
    assert_eq!(device["here"], true);
    assert_eq!(device["origin"], WINDOW);
    assert!(!device["name"].as_str().unwrap().is_empty());
    // Again, as after an update: the same record.
    let again = engine.banda(&["devices", "add", "--self", "--key", &public(&key)]);
    assert_eq!(again["ok"]["id"], device["id"]);
    assert_eq!(
        engine.banda(&["devices", "list"])["ok"]["devices"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // It comes in by its key, the host proves its own, and it is the
    // Person there: it lists the devices, as only the Person does.
    let (mut socket, welcome) = come_in(engine.door(), &device["id"], &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let door = &welcome["door"];
    assert_eq!(door["host_key"], host_key.as_str());
    let proved = welcome_message(NONCE, serde_json::from_value(device["id"].clone()).unwrap());
    let sig = URL_SAFE_NO_PAD
        .decode(door["sig"].as_str().unwrap())
        .unwrap();
    let host = URL_SAFE_NO_PAD.decode(&host_key).unwrap();
    assert!(
        UnparsedPublicKey::new(&ED25519, host)
            .verify(proved.as_bytes(), &sig)
            .is_ok()
    );
    let call = json!({ "type": "call", "id": 1, "method": "network.list" });
    say(&mut socket, call).await;
    let mine = next(&mut socket).await["ok"]["devices"][0].clone();
    assert_eq!(mine["id"], device["id"]);
    // Named by its Person, the owner, as each member's device is, so the
    // page counts each one's by who it is (#2869).
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    assert_eq!(mine["person"], members[0]["person"], "{members}");
    assert_eq!(members[0]["owner"], true, "{members}");

    // Another key gets nothing by its ID.
    let (_, refused) = come_in(engine.door(), &device["id"], &self::key()).await;
    assert_eq!(refused["reason"]["code"], "forbidden", "{refused}");

    // Removed by its name from the console: its session ends at once.
    let name = device["name"].as_str().unwrap();
    engine.banda(&["devices", "remove", name]);
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
    let (_, after) = come_in(engine.door(), &device["id"], &key).await;
    assert_eq!(after["reason"]["code"], "revoked", "{after}");
    assert_eq!(
        engine.banda(&["devices", "list"])["ok"]["devices"],
        json!([])
    );

    // One pairing even though the window asked twice, one removal
    // and one refused hello. The session ending is no second refusal.
    let log = logged(&engine);
    let id = device["id"].as_str().unwrap();
    for (event, by) in [
        ("device paired", "console"),
        ("device removed", "console"),
        ("device refused as revoked", "door"),
    ] {
        let mut lines = log.lines().filter(|line| line.contains(event));
        let line = lines.next().unwrap_or_else(|| panic!("missing {event}"));
        assert!(lines.next().is_none(), "repeated {event}");
        assert!(line.contains(&format!("device={id}")));
        assert!(line.contains(&format!("name={name:?}")));
        assert!(line.contains("kind=Desktop"));
        assert!(line.contains(&format!("by={by}")));
        assert!(!line.contains(&public(&key)) && !line.contains(&host_key));
    }

    // A window can have been paired under a new ID at home. The log
    // names both the device here and the ID that knocked there.
    let other = banda_kernel::DeviceId::new();
    let (_, after) = come_in(engine.door(), &json!(other), &key).await;
    assert_eq!(after["reason"]["code"], "revoked", "{after}");
    let log = logged(&engine);
    let refused: Vec<_> = log
        .lines()
        .filter(|line| line.contains("device refused as revoked"))
        .collect();
    assert_eq!(refused.len(), 2);
    assert!(refused[1].contains(&format!("device={id}")));
    assert!(refused[1].contains(&format!("hello={other}")));
    assert!(!refused[1].contains(&public(&key)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_key_and_the_devices_outlive_the_engine() {
    let engine = Engine::start();
    let host_key = engine.host_key().to_owned();
    let key = key();
    let paired = engine.banda(&["devices", "add", "--self", "--key", &public(&key)]);
    let device = paired["ok"]["id"].clone();
    let dir = engine.stop();

    let engine = Engine::start_in(dir);
    assert_eq!(
        engine.host_key(),
        host_key,
        "the same machine, to its devices"
    );
    let (_, welcome) = come_in(engine.door(), &device, &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    // Both are the machine's own, kept from other users.
    #[cfg(unix)]
    for name in ["host.key", "network.json"] {
        use std::os::unix::fs::PermissionsExt;
        let file = engine.dir.path().join("state").join(name);
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

#[test]
fn the_api_is_not_reached_through_a_proxy() {
    let engine = Engine::start();
    let api = engine.running["port"].as_u64().unwrap();
    let upgrade = "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n";
    // As it is, the API takes the upgrade.
    let here = format!("127.0.0.1:{api}");
    assert!(get_upgrade(api, &here, upgrade, "").contains("101"));
    // What a proxy adds, as `tailscale serve` does, or a name that is not
    // this machine's loopback: the owner's secret is for programs here.
    for added in [
        "X-Forwarded-For: 100.64.0.7\r\n",
        "Forwarded: for=100.64.0.7\r\n",
        "Tailscale-User-Login: someone@example.com\r\n",
    ] {
        let answer = get_upgrade(api, &here, upgrade, added);
        assert!(answer.contains("403"), "{added}");
    }
    assert!(get_upgrade(api, "arc.example.ts.net", upgrade, "").contains("403"));
}

/// The first line of the answer to a WebSocket upgrade at `/ws` on this
/// machine's `port`, by a request that names it `host`, with what a proxy
/// `added`.
fn get_upgrade(port: u64, host: &str, upgrade: &str, added: &str) -> String {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    write!(
        stream,
        "GET /ws HTTP/1.1\r\nHost: {host}\r\n{upgrade}{added}\r\n"
    )
    .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    line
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

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_asks_at_the_door_and_the_person_allows_it_by_the_code_on_its_screen() {
    let engine = Engine::start();
    let browser = key();
    let (mut socket, challenge, asked) = ask(engine.door(), &browser, "Safari on Roma's Mac").await;
    assert_eq!(asked["type"], "asked", "{asked}");
    let code = asked["code"].as_str().unwrap().to_owned();
    // Nothing is paired by asking.
    assert_eq!(
        engine.banda(&["devices", "list"])["ok"]["devices"],
        json!([])
    );

    // The Person types the code they read on the browser, at this
    // machine's console: the browser is paired from where it asked.
    let allowed = engine.banda(&["devices", "allow", &code]);
    let device = &allowed["ok"];
    assert_eq!(device["name"], "Safari on Roma's Mac");
    assert_eq!(device["kind"], "browser");
    assert_eq!(device["origin"], BROWSER);
    assert_eq!(device["key"], public(&browser).as_str());
    // The browser hears it, in the machine's own word.
    let paired = next(&mut socket).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    assert_eq!(paired["device"], device["id"]);
    let said = paired_message(
        challenge["nonce"].as_str().unwrap(),
        &public(&browser),
        serde_json::from_value(device["id"].clone()).unwrap(),
    );
    let host = URL_SAFE_NO_PAD.decode(engine.host_key()).unwrap();
    let sig = URL_SAFE_NO_PAD
        .decode(paired["sig"].as_str().unwrap())
        .unwrap();
    assert!(
        UnparsedPublicKey::new(&ED25519, host)
            .verify(said.as_bytes(), &sig)
            .is_ok()
    );
    // The code is used: it allows nothing again.
    let again = engine.refused(&["devices", "allow", &code]);
    assert_eq!(again["error"]["code"], "not_found", "{again}");

    // Another asks and is refused: it is told, and stays a stranger.
    let other = key();
    let (mut socket, _, asked) = ask(engine.door(), &other, "Someone's phone").await;
    let code = asked["code"].as_str().unwrap().to_owned();
    engine.banda(&["devices", "refuse", &code]);
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    let listed = engine.banda(&["devices", "list"]);
    assert_eq!(listed["ok"]["devices"].as_array().unwrap().len(), 1);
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

#[test]
fn a_machine_whose_door_is_served_nowhere_makes_no_invitation() {
    let engine = Engine::start_on(tempfile::tempdir().unwrap(), Some(String::new()));
    let refused = engine.refused(&["devices", "invite"]);
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_device_with_an_invitation_is_paired_with_no_one_asked_and_no_second_one_is() {
    let engine = Engine::start_served();
    let made = engine.banda(&["devices", "invite"]);
    let invitation = made["ok"].clone();
    assert_eq!(invitation["host_key"], engine.host_key());
    // Its link, read by its id, is the door, the host key and the secret.
    let read = link_of(&engine, &made);
    let secret = read["secret"].as_str().unwrap().to_owned();
    let link = format!("{SERVED}/#{}.{secret}", engine.host_key());
    assert_eq!(read["links"], json!([link]));

    // A proof made for another device's key lets this one in nowhere,
    // and uses nothing up.
    let (phone, other) = (key(), key());
    let stolen = |nonce: &str| proof(&secret, nonce, &phone);
    let (_, _, goodbye) = ask_invited(engine.door(), &other, "Not the phone", Some(&stolen)).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");

    // The device it is for asks with its proof: asked, then paired, and
    // nobody allowed it.
    let mine = |nonce: &str| proof(&secret, nonce, &phone);
    let (mut socket, challenge, asked) =
        ask_invited(engine.door(), &phone, "Roma's phone", Some(&mine)).await;
    assert_eq!(asked["type"], "asked", "{asked}");
    let paired = next(&mut socket).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    let listed = engine.banda(&["devices", "list"]);
    let devices = listed["ok"]["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 1, "{listed}");
    let device = &devices[0];
    assert_eq!(device["id"], paired["device"]);
    assert_eq!(device["name"], "Roma's phone");
    assert_eq!(device["origin"], BROWSER);
    assert_eq!(device["invited"], true);
    // The machine says which invitation let it in: so the window that
    // made one tells its device from one an earlier invitation let in.
    let used = json!([{ "invitation": invitation["id"], "device": device["id"] }]);
    assert_eq!(listed["ok"]["invited"], used, "{listed}");
    // The machine's own word, as for a device the Person allowed.
    let said = paired_message(
        challenge["nonce"].as_str().unwrap(),
        &public(&phone),
        serde_json::from_value(device["id"].clone()).unwrap(),
    );
    let host = URL_SAFE_NO_PAD.decode(engine.host_key()).unwrap();
    let sig = URL_SAFE_NO_PAD
        .decode(paired["sig"].as_str().unwrap())
        .unwrap();
    assert!(
        UnparsedPublicKey::new(&ED25519, host)
            .verify(said.as_bytes(), &sig)
            .is_ok()
    );
    // It comes in as that device.
    let (_, welcome) = come_in_from(engine.door(), &device["id"], &phone, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // The invitation is used: a second device with the same secret, and
    // its own true proof, stays a stranger.
    let second = |nonce: &str| proof(&secret, nonce, &other);
    let (_, _, goodbye) = ask_invited(engine.door(), &other, "A second", Some(&second)).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    // The device it let in may have lost the door's word on the way: it
    // asks again by the same link, and is told the device it is already.
    let (mut socket, _, asked) =
        ask_invited(engine.door(), &phone, "Roma's phone", Some(&mine)).await;
    assert_eq!(asked["type"], "asked", "{asked}");
    assert_eq!(next(&mut socket).await["device"], device["id"]);
    let listed = engine.banda(&["devices", "list"]);
    assert_eq!(listed["ok"]["devices"].as_array().unwrap().len(), 1);

    // A second invitation, which the same device opens: it is paired
    // already and comes in as it is, the machine says it came by this
    // one too, and no other device comes in by it.
    let again = engine.banda(&["devices", "invite"]);
    assert_ne!(again["ok"]["id"], invitation["id"]);
    let secret = secret_of(&engine, &again);
    let known = |nonce: &str| proof(&secret, nonce, &phone);
    let (mut socket, _, _) = ask_invited(engine.door(), &phone, "Roma's phone", Some(&known)).await;
    assert_eq!(next(&mut socket).await["device"], device["id"]);
    let listed = engine.banda(&["devices", "list"]);
    assert_eq!(listed["ok"]["devices"].as_array().unwrap().len(), 1);
    let used = json!([
        { "invitation": invitation["id"], "device": device["id"] },
        { "invitation": again["ok"]["id"], "device": device["id"] },
    ]);
    assert_eq!(listed["ok"]["invited"], used, "{listed}");
    let second = |nonce: &str| proof(&secret, nonce, &other);
    let (_, _, goodbye) = ask_invited(engine.door(), &other, "A second", Some(&second)).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");

    // What a device invited comes in no more once that device is removed.
    let (mut session, _) = come_in_from(engine.door(), &device["id"], &phone, Some(BROWSER)).await;
    let made = called(
        &mut session,
        json!({
            "type": "call", "id": 1, "method": "network.invite",
            "command": banda_kernel::CommandId::new(), "params": {},
        }),
    )
    .await;
    let theirs = secret_in(&mut session, &made).await;
    engine.banda(&["devices", "remove", "Roma's phone"]);
    let late = |nonce: &str| proof(&theirs, nonce, &other);
    let (_, _, goodbye) = ask_invited(engine.door(), &other, "Too late", Some(&late)).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
}

/// An `ssh` for the test, in `bin` of `here`: the machine it reaches is
/// `there`'s engine, on this one. With `-W` it carries its stdin and
/// stdout to the port named, as ssh does; with `-L` it listens here and
/// carries each connection there, by perl, as bash listens on nothing; with
/// `-G` it says a config that forwards nothing; else it runs the command it
/// is given on `there`'s places. Each start but `-G` is a line of
/// `ssh-starts` in `here`: what it did. It says nothing of its own: the reader it
/// ends may have gone already, as when the door closes first, and bash's
/// word of that fell into the middle of the CLI's refusal (#2461).
#[cfg(unix)]
fn fake_ssh(here: &tempfile::TempDir, there: &tempfile::TempDir) -> String {
    use std::os::unix::fs::PermissionsExt;
    let at = |name: &str| there.path().join(name).display().to_string();
    let script = format!(
        "#!/bin/bash\nfor arg; do last=$arg; done\n\
         [ \"$1\" = -G ] && exit 0\necho \"$last\" >> \"${{0%/*}}/../ssh-starts\"\n\
         while [ $# -gt 0 ]; do\n  \
         if [ \"$1\" = -L ]; then exec perl -e '{CARRIES}' \"$2\"; fi\n  \
         if [ \"$1\" = -W ]; then\n    exec 3<>\"/dev/tcp/127.0.0.1/${{2#127.0.0.1:}}\" || exit 255\n    \
         cat <&3 &\n    cat >&3\n    kill $! 2>/dev/null\n    exit 0\n  fi\n  shift\ndone\n\
         export BANDA_CONFIG='{}' BANDA_ROOT='{}' BANDA_DATA='{}' BANDA_STATE='{}' BANDA_CACHE='{}'\n\
         exec sh -c \"$last\"\n",
        at("config"),
        at("root"),
        at("data"),
        at("state"),
        at("cache"),
    );
    let bin = here.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("ssh"), script).unwrap();
    std::fs::set_permissions(bin.join("ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// #3380, E: the CLI is a device of this machine, the Person's `banda`
/// CLI, and this machine's engine brings another for it as it brings one
/// for the window: `banda pair` and `banda --host` go by that engine, which
/// keeps the one record of the machine, and no `cli-hosts.json` is written.
/// A CLI paired before is taken as it was, with no ssh asked to pair it;
/// one kept by a host key that door does not prove is paired again by the
/// login.
#[cfg(unix)]
#[test]
fn the_cli_pairs_by_its_ssh_login_and_acts_on_another_machine_as_a_device_of_its_own() {
    let arc = Engine::start();
    let (here, _) = an_engine_beside(&arc);
    let mine = |args: &[&str]| {
        let output = banda(&here.dir, args).output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let erred = String::from_utf8_lossy(&output.stderr).into_owned();
        // `status` says its refusal on stdout, as another machine's window
        // reads it; any other command on stderr.
        let value: Value = match serde_json::from_str(&said) {
            Ok(value) => value,
            Err(_) => refusal(&output.stderr),
        };
        (output.status.success(), value, erred)
    };

    // Paired by the login: arc lists it as a CLI, with no origin, and so
    // does this machine, as the Person's.
    let (ok, paired, erred) = mine(&["pair", "arc"]);
    assert!(ok, "{paired} {erred}");
    assert_eq!(paired["ok"]["host_key"], arc.host_key());
    let devices = arc.banda(&["devices", "list"]);
    let device = &devices["ok"]["devices"][0];
    assert_eq!(device["id"], paired["ok"]["device"]);
    assert_eq!(device["kind"], "cli");
    assert!(
        device["name"].as_str().unwrap().ends_with("CLI"),
        "{device}"
    );
    assert!(device.get("origin").is_none_or(Value::is_null), "{device}");
    let ours = here.banda(&["devices", "list"]);
    let cli = (ours["ok"]["devices"].as_array().unwrap().iter())
        .find(|one| one["kind"] == "cli")
        .cloned()
        .unwrap_or_else(|| panic!("{ours}"));
    assert!(cli.get("origin").is_none_or(Value::is_null), "{cli}");
    assert_eq!(cli["key"], device["key"], "one key, here and there");
    // Its key is its owner's alone.
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(here.dir.path().join("state/cli.key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }

    // Through the door, as that device: status as arc's engine says it,
    // and a call that only the Person makes.
    let (ok, status, erred) = mine(&["--host", "arc", "status"]);
    assert!(ok, "{status} {erred}");
    assert_eq!(status["running"], true);
    assert_eq!(status["protocol"], PROTOCOL);
    assert_eq!(status.get("system"), None, "this machine's is not arc's");
    let (ok, listed, erred) = mine(&["--host", "arc", "call", "network.list"]);
    assert!(ok, "{listed} {erred}");
    assert_eq!(listed["ok"]["host_key"], arc.host_key());
    // What is this machine's alone is refused there, and the engine keeps
    // the record: none is written beside it.
    let (ok, refused, _) = mine(&["--host", "arc", "stop"]);
    assert!(!ok);
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    assert!(!here.dir.path().join("state/cli-hosts.json").exists());
    assert_eq!(paired_by_ssh(&here), 1, "{:#?}", ssh_starts(&here));

    // What a CLI from before kept is taken once, as it was paired: no ssh
    // pairs it again, and the file stays as it was.
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let before = public(&Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap());
    std::fs::write(here.dir.path().join("state/cli.key"), pkcs8.as_ref()).unwrap();
    let add = [
        "devices", "add", "--key", &before, "--kind", "cli", "--name", "old CLI",
    ];
    let added = arc.banda(&add);
    let device = added["ok"]["id"].clone();
    let kept = json!({ "arc": { "host_key": arc.host_key(), "device": device, "door": 1 } });
    let file = here.dir.path().join("state/cli-hosts.json");
    std::fs::write(&file, kept.to_string()).unwrap();
    let (ok, listed, erred) = mine(&["--host", "arc", "call", "network.list"]);
    assert!(ok, "{listed} {erred}");
    assert!(here.dir.path().join("state/cli-hosts.moved").exists());
    assert_eq!(paired_by_ssh(&here), 1, "{:#?}", ssh_starts(&here));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept.to_string());

    // Where ssh fails, the CLI says why, as the engine says it.
    let ssh = "#!/bin/sh\n[ \"$1\" = -G ] && exit 0\n\
               echo 'roma@arc: Permission denied (publickey).' >&2\nexit 255\n";
    std::fs::write(here.dir.path().join("bin/ssh"), ssh).unwrap();
    let mut row = std::fs::read_to_string(here.dir.path().join("config/hosts.toml")).unwrap();
    row = row.replace("name = \"arc\"", "name = \"devbox\"");
    std::fs::write(here.dir.path().join("config/hosts.toml"), &row).unwrap();
    let (ok, refused, erred) = mine(&["pair", "devbox"]);
    assert!(!ok, "{refused}");
    assert!(erred.contains("ssh could not reach roma@arc"), "{erred}");

    // A record of arc whose host key arc's door does not prove: this
    // machine's engine believes arc about its own key as ssh reaches it, as
    // for the window, keeps that one, and pairs the CLI there again by the
    // login; the door the CLI comes to proves it.
    let dir = here.stop();
    let path = fake_ssh(&dir, &arc.dir);
    let hosts = dir.path().join("config/hosts.toml");
    std::fs::write(&hosts, row.replace("name = \"devbox\"", "name = \"arc\"")).unwrap();
    let brought = dir.path().join("state/brought.json");
    let was = std::fs::read_to_string(&brought).unwrap();
    std::fs::write(&brought, was.replace(arc.host_key(), &public(&key()))).unwrap();
    let here = Engine::start_on(dir, Some(path));
    let mut asked = banda(&here.dir, &["--host", "arc", "call", "network.list"]);
    let output = asked.output().unwrap();
    let erred = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{erred}");
    let listed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(listed["ok"]["host_key"], arc.host_key(), "{listed}");
    let kept: Value = serde_json::from_slice(&std::fs::read(&brought).unwrap()).unwrap();
    let kept = (kept.as_array().unwrap().iter()).find(|one| one["key"] == before.as_str());
    assert_eq!(kept.unwrap()["host_key"], arc.host_key(), "{kept:?}");
    assert_eq!(paired_by_ssh(&here), 2, "{:#?}", ssh_starts(&here));
}

/// #4646: a device the Person removed is not added back by a program's
/// own run. The CLI removed here, `--host` is refused with the line that
/// adds it back; removed on arc, its login there is refused so too. Only
/// `banda devices add --again`, the Person's, lets it in again.
#[cfg(unix)]
#[test]
fn a_removed_cli_is_let_in_again_only_by_the_person() {
    let arc = Engine::start();
    let (here, _) = an_engine_beside(&arc);
    let host = || {
        let args = ["--host", "arc", "call", "network.list"];
        let output = banda(&here.dir, &args).output().unwrap();
        let erred = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.success(), erred)
    };
    let (ok, erred) = host();
    assert!(ok, "{erred}");
    let devices = here.banda(&["devices", "list"]);
    let cli = (devices["ok"]["devices"].as_array().unwrap().iter())
        .find(|one| one["kind"] == "cli")
        .cloned()
        .unwrap_or_else(|| panic!("{devices}"));
    let (key, name) = (cli["key"].as_str().unwrap(), cli["name"].as_str().unwrap());

    // Removed here: no run of its own pairs it again, and it says how.
    here.banda(&["devices", "remove", cli["id"].as_str().unwrap()]);
    let (ok, erred) = host();
    assert!(!ok, "{erred}");
    assert!(
        erred.contains("This device was removed from this machine. Only you can add it back"),
        "{erred}"
    );
    assert!(
        erred.contains(&format!("devices add --again --kind cli --key {key}")),
        "{erred}"
    );
    let again = [
        "devices", "add", "--key", key, "--name", name, "--kind", "cli", "--again",
    ];
    here.banda(&again);
    let (ok, erred) = host();
    assert!(ok, "{erred}");

    // Removed on arc: its login there is refused, and says the line to run
    // there; the Person runs it, and the CLI comes in.
    let theirs = arc.banda(&["devices", "list"]);
    let there = (theirs["ok"]["devices"].as_array().unwrap().iter())
        .find(|one| one["key"] == key)
        .unwrap_or_else(|| panic!("{theirs}"))["id"]
        .clone();
    arc.banda(&["devices", "remove", there.as_str().unwrap()]);
    let pairings = paired_by_ssh(&here);
    let (ok, erred) = host();
    assert!(!ok, "{erred}");
    assert!(erred.contains("arc did not pair this banda"), "{erred}");
    assert!(
        erred.contains(&format!("run on arc: banda devices add --key {key}")),
        "{erred}"
    );
    assert!(erred.contains("--kind cli --again"), "{erred}");
    assert_eq!(
        paired_by_ssh(&here),
        pairings + 1,
        "{:#?}",
        ssh_starts(&here)
    );
    arc.banda(&again);
    let (ok, erred) = host();
    assert!(ok, "{erred}");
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

/// An engine whose `hosts.toml` reaches `there` by a fake ssh alone, and the
/// seed of its own window's key.
#[cfg(unix)]
fn an_engine_beside(there: &Engine) -> (Engine, [u8; 32]) {
    let dir = signed_in_as(&[]);
    let path = fake_ssh(&dir, &there.dir);
    std::fs::create_dir_all(dir.path().join("config")).unwrap();
    let row = format!(
        "[[hosts]]\nname = \"arc\"\nssh = \"roma@arc\"\nbanda = \"{}\"\n",
        env!("CARGO_BIN_EXE_banda")
    );
    std::fs::write(dir.path().join("config/hosts.toml"), row).unwrap();
    let here = Engine::start_on(dir, Some(path));
    let seed = [7; 32];
    let key = public(&Ed25519KeyPair::from_seed_unchecked(&seed).unwrap());
    here.banda(&["devices", "add", "--self", "--key", &key]);
    (here, seed)
}

/// How many times `here`'s ssh paired a device there.
#[cfg(unix)]
fn paired_by_ssh(here: &Engine) -> usize {
    (ssh_starts(here).iter())
        .filter(|one| one.contains("devices add"))
        .count()
}

#[cfg(unix)]
fn ssh_starts(here: &Engine) -> Vec<String> {
    let starts = std::fs::read_to_string(here.dir.path().join("ssh-starts"));
    (starts.unwrap_or_default().lines())
        .map(str::to_owned)
        .collect()
}

/// #3380: the engine of this machine brings a row of `hosts.toml` by its
/// own ssh, and no other road there is: the window is paired there, the
/// line carries its page's session, and one that ends is made again.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_window_brings_a_machine_by_ssh_and_is_held_there_while_it_is_heard() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    let live = brings.until("live");
    assert_eq!(live["reach"]["ssh"], true, "{live}");
    assert_eq!(live["host_key"], arc.host_key(), "{live}");
    // How it runs there, the pairing, and the line: one ssh each.
    let starts = ssh_starts(&here);
    assert_eq!(starts.len(), 3, "{starts:#?}");
    // arc knows the window as a desktop from Banda's own page.
    let devices = arc.banda(&["devices", "list"]);
    let device = devices["ok"]["devices"][0].clone();
    assert_eq!(device["id"], live["device"], "{devices}");
    assert_eq!(device["kind"], "desktop", "{device}");
    assert_eq!(device["origin"], WINDOW, "{device}");
    // The page's session goes to arc's door by the line.
    let port = |held: &Value| -> u64 {
        let address = held["address"].as_str().unwrap().to_owned();
        let port = address.strip_prefix("ws://127.0.0.1:").unwrap();
        port.strip_suffix("/ws").unwrap().parse().unwrap()
    };
    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let (_socket, welcome) = come_in(port(&live), &live["device"], &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // Its ssh ends: away, with why, then there again, paired once only.
    let line = format!("127.0.0.1:{}:127.0.0.1:{}", port(&live), arc.door());
    let killed = Command::new("pkill").args(["-f", &line]).status().unwrap();
    assert!(killed.success());
    let away = brings.until("away");
    let why = away["reach"]["why"].as_str().unwrap();
    assert!(why.starts_with("it stopped answering through ssh"), "{why}");
    let again = brings.until("live");
    assert_eq!(again["device"], live["device"], "{again}");
    assert_eq!(paired_by_ssh(&here), 1);

    // Nobody hears it: its ssh goes with it.
    let line = format!("127.0.0.1:{}:127.0.0.1:{}", port(&again), arc.door());
    drop(brings);
    let gone = common::wait_for(Duration::from_secs(10), || {
        let found = Command::new("pgrep").args(["-f", &line]).output().unwrap();
        found.stdout.is_empty().then_some(())
    });
    assert!(gone.is_some(), "the line outlives its window");

    // #5056. The door now says the window was removed. Its signed
    // answer stands when the login cannot pair the window again.
    arc.banda(&["devices", "remove", device["id"].as_str().unwrap()]);
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    let refused = brings.until("refused");
    assert_eq!(refused["host_key"], arc.host_key(), "{refused}");
    assert_eq!(paired_by_ssh(&here), 2);
    assert_eq!(refused["reach"]["code"], "revoked", "{refused}");

    // #5208. It is paired there again, and a window hands the new ID, with
    // a door that does not answer: ssh goes by it, and pairs nothing.
    let public = public(&key);
    let again = arc.banda(&[
        "devices", "add", "--key", &public, "--name", "window", "--kind", "desktop", "--origin",
        WINDOW, "--again",
    ]);
    let new = again["ok"]["id"].clone();
    assert_ne!(new, device["id"], "{again}");
    let own = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let machine = json!({
        "name": "arc", "host_key": arc.host_key(), "device": new, "door": "https://arc.invalid",
    });
    let hand = json!({ "device": own, "machines": [machine] });
    here.banda(&["call", "network.hand", "--params", &hand.to_string()]);
    let live = brings.until("live");
    assert_eq!(live["reach"]["ssh"], true, "{live}");
    assert_eq!(live["device"], new, "{live}");
    assert_eq!(paired_by_ssh(&here), 2);
}

/// #5301: which row of `hosts.toml` a machine is, is this engine's word to
/// a program here, now and as the file is changed by hand; a device at the
/// door hears of no row, and of no machine only ssh reaches.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_program_here_is_told_which_row_a_machine_is_and_a_device_is_not() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let device = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let whose = json!({ "device": device });
    let hears = Hearing::of(&here, "network.machines", &whose, Duration::from_secs(60));
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    brings.until("live");
    let said = hears.hear(|word| word[0]["row"] == "arc");
    assert_eq!(said[0]["host_key"], arc.host_key(), "{said}");
    assert_eq!(said[0].get("door"), None, "{said}");

    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let (mut socket, _) = come_in(here.door(), &device, &key).await;
    let own = json!({ "type": "stream", "id": 1, "method": "network.machines" });
    called(&mut socket, own).await;
    let told = next(&mut socket).await.to_string();
    assert!(!told.contains(arc.host_key()), "{told}");

    // Handed with a door too, and its row written anew by hand, at that
    // door and by another name.
    let door = "https://arc.invalid";
    let machine = json!({
        "name": "arc", "host_key": arc.host_key(), "device": said[0]["device"], "door": door,
    });
    let hand = json!({ "device": device, "machines": [machine] });
    here.banda(&["call", "network.hand", "--params", &hand.to_string()]);
    hears.hear(|word| word[0]["row"] == "arc" && word[0]["door"] == door);
    let told = next(&mut socket).await.to_string();
    assert!(told.contains(arc.host_key()), "{told}");
    assert!(!told.contains("\"row\""), "{told}");
    let row = format!("[[hosts]]\nname = \"attic\"\ndoor = \"{door}\"\n");
    let hosts = here.dir.path().join("config/hosts.toml");
    std::fs::write(&hosts, row).unwrap();
    hears.hear(|word| word[0]["row"] == "attic");
    std::fs::write(&hosts, "").unwrap();
    hears.hear(|word| word[0]["door"] == door && word[0].get("row").is_none());
}

/// #3352: a machine only ssh reaches is made one network with this one on
/// the session its hold keeps, as any other road's: both know each other,
/// and the window is held there after it as a device of that network.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_machine_only_ssh_reaches_becomes_one_network_with_this_one() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    let brings = Hearing::of(&here, "network.bring", &ask, Duration::from_secs(60));
    let live = brings.until("live");
    let address = live["address"].clone();
    let unite = json!({ "host_key": arc.host_key(), "name": "arc", "here": "laptop" });
    let united = here.banda(&["call", "network.unite", "--params", &unite.to_string()]);
    assert_eq!(united["ok"]["united"], true, "{united}");
    let members = |of: &Engine| {
        let list = of.banda(&["call", "network.list"]);
        list["ok"]["machines"].as_array().unwrap().len()
    };
    let both = common::wait_for(Duration::from_secs(20), || {
        (members(&here) == 2 && members(&arc) == 2).then_some(())
    });
    assert!(both.is_some(), "{} and {}", members(&here), members(&arc));
    // The window is one device of it, and its hold is live by the id it
    // knows there, which that machine takes as this one (#4698).
    let device = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let held = match live["device"] == device {
        true => live.clone(),
        false => brings.until("live"),
    };
    assert_eq!(held["device"], live["device"], "{held}");
    // By the line there was, so what a page asks there meanwhile, as Add's,
    // is not cut.
    assert_eq!(held["address"], address, "{held}");
    let known = arc.banda(&["devices", "list"]);
    let devices = known["ok"]["devices"].as_array().unwrap();
    assert!(devices.iter().any(|one| one["id"] == device), "{known}");
}

/// #3380, Roma's word: only the Person's gesture on this machine has the
/// engine go to a machine by ssh. A device at the door is refused each
/// method that does, a seed that is no window's key is refused, an address
/// that is an option of ssh's or holds one is no address, and none of them
/// starts an ssh. An Agent's pass is refused them in `engine.rs`.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn no_agent_and_no_device_at_the_door_has_the_engine_start_an_ssh() {
    let arc = Engine::start();
    let (here, seed) = an_engine_beside(&arc);
    let ask = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode(seed) });
    // The window's own key, at the door.
    let key = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
    let device = here.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let (mut socket, welcome) = come_in(here.door(), &device, &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    for (id, (kind, method, params)) in (1..).zip([
        ("stream", "bring", ask),
        ("call", "try_ssh", json!({ "ssh": "roma@arc" })),
        ("call", "install", json!({ "ssh": "roma@arc" })),
        ("stream", "installing", json!({ "ssh": "roma@arc" })),
        ("call", "cancel_install", json!({ "ssh": "roma@arc" })),
        ("call", "stop_there", json!({ "name": "arc" })),
        (
            "stream",
            "open_port",
            json!({ "name": "arc", "port": 3000 }),
        ),
    ]) {
        let mut frame = json!({
            "type": kind, "id": id, "method": format!("network.{method}"), "params": params,
        });
        if ["install", "cancel_install", "stop_there"].contains(&method) {
            frame["command"] = json!(banda_kernel::CommandId::new());
        }
        let refused = called(&mut socket, frame).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{method}: {refused}");
    }
    // A program here, by a key that is no window's.
    let other = json!({ "name": "arc", "seed": URL_SAFE_NO_PAD.encode([9u8; 32]) });
    let refused = here.refused(&["call", "network.bring", "--params", &other.to_string()]);
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    // An address the Person typed is where ssh goes, and nothing it is told.
    for typed in [
        "-oProxyCommand=touch ssh-starts",
        "-W",
        "arc -oProxyCommand=x",
        "arc\t-L1:arc:1",
        "arc\n-v",
        "arc;reboot",
        "$(reboot)",
        "",
    ] {
        for method in ["network.try_ssh", "network.install"] {
            let typed = json!({ "ssh": typed }).to_string();
            let refused = here.refused(&["call", method, "--params", &typed]);
            assert_eq!(
                refused["error"]["code"], "invalid",
                "{method} {typed}: {refused}"
            );
        }
    }
    let odd = json!({ "ssh": "roma@arc", "banda": "/bin/banda; reboot" }).to_string();
    let refused = here.refused(&["call", "network.try_ssh", "--params", &odd]);
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    assert_eq!(ssh_starts(&here), Vec::<String>::new());
}

/// What the engine answers the call `frame` on `socket`.
async fn called(socket: &mut Socket, frame: Value) -> Value {
    say(socket, frame).await;
    next(socket).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_the_person_expects_comes_in_by_its_host_key_for_one_move_and_leaves() {
    let engine = Engine::start();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let project = made["ok"]["id"].as_str().unwrap().to_owned();

    // The Person, at this machine, tells it to expect arc by arc's host
    // key: it answers the device arc is here, and how its door is found.
    let arc = key();
    let params = json!({ "key": public(&arc), "name": "arc", "project": project });
    let expected = engine.banda(&["call", "network.expect", "--params", &params.to_string()]);
    let guest = &expected["ok"]["guest"];
    assert_eq!(expected["ok"]["host_key"], engine.host_key());
    assert_eq!(guest["name"], "arc");
    let listed = engine.banda(&["devices", "list"]);
    assert_eq!(listed["ok"]["guests"][0]["id"], guest["id"]);
    assert_eq!(listed["ok"]["devices"], json!([]));

    // arc's engine comes in by that key, from no page, and the host
    // proves its own.
    let (mut socket, welcome) = come_in_from(engine.door(), &guest["id"], &arc, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["door"]["host_key"], engine.host_key());
    // Another key gets nothing by its ID.
    let (_, posing) = come_in_from(engine.door(), &guest["id"], &key(), None).await;
    assert_eq!(posing["reason"]["code"], "forbidden", "{posing}");

    // What a move needs reaches its handler, which refuses a move it
    // does not know in its own words: the door let it through.
    let command = || banda_kernel::CommandId::new();
    let piece = json!({
        "type": "call", "id": 1, "method": "agents.take_piece", "command": command(),
        "params": { "move": "none", "part": "task", "at": 0, "data": "" },
    });
    let taken = called(&mut socket, piece).await;
    assert_ne!(taken["error"]["code"], "forbidden", "{taken}");
    // Nothing else does, though the Person may: it sends no message,
    // reads no Task, lists no device, and hears no log.
    for (method, params) in [
        ("agents.send", json!({ "text": "hello" })),
        ("agents.packed", json!({ "move": "none", "at": 0 })),
        ("network.list", json!({})),
        ("network.expect", params.clone()),
        ("projects.list", json!({})),
    ] {
        let call = json!({
            "type": "call", "id": 2, "method": method, "command": command(), "params": params,
        });
        let refused = called(&mut socket, call).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{method}: {refused}");
        let words = refused["error"]["message"].as_str().unwrap();
        assert!(
            words.contains("only what its move needs"),
            "{method}: {words}"
        );
    }
    let follow = json!({ "type": "subscribe", "id": 3, "project": project, "after": 0 });
    assert_eq!(
        called(&mut socket, follow).await["error"]["code"],
        "forbidden"
    );

    // Its move ended: it says so, its session ends, and this machine
    // expects it no more.
    let leave = json!({
        "type": "call", "id": 4, "method": "network.leave", "command": command(),
    });
    say(&mut socket, leave).await;
    let (mut left, mut goodbye) = (false, false);
    for _ in 0..2 {
        let frame = next(&mut socket).await;
        left |= frame["id"] == 4 && frame.get("error").is_none();
        goodbye |= frame["reason"]["code"] == "revoked";
    }
    assert!(left && goodbye, "it left, and was told its session ended");
    assert_eq!(
        engine.banda(&["devices", "list"])["ok"]["guests"],
        json!([])
    );
    let (_, after) = come_in_from(engine.door(), &guest["id"], &arc, None).await;
    assert_eq!(after["reason"]["code"], "forbidden", "{after}");

    // Expected again, the Person removes it by its name from the
    // console, as a device.
    let again = engine.banda(&["call", "network.expect", "--params", &params.to_string()]);
    let guest = &again["ok"]["guest"];
    let (mut socket, welcome) = come_in_from(engine.door(), &guest["id"], &arc, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    engine.banda(&["devices", "remove", "arc"]);
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
    assert_eq!(
        engine.banda(&["devices", "list"])["ok"]["guests"],
        json!([])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_admitted_to_a_network_lets_its_devices_in_and_a_removal_holds_at_both_doors() {
    let (arc, mac) = (Engine::start(), Engine::start());
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    // A phone the Person paired on arc: the Mac does not know it.
    let phone = key();
    let added = arc.banda(&[
        "devices",
        "add",
        "--key",
        &public(&phone),
        "--name",
        "Phone",
        "--kind",
        "phone",
    ]);
    let device = added["ok"]["id"].clone();
    let (_, unknown) = come_in_from(mac.door(), &device, &phone, None).await;
    assert_eq!(unknown["reason"]["code"], "forbidden", "{unknown}");

    // arc admits the Mac by its host key, the Mac joins by arc's log, and
    // arc takes what the Mac had: one network.
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    // The network's own, the phone, the Mac, and what the Mac says its
    // owner went by before.
    assert_eq!(
        joined["ok"]["entries"].as_array().unwrap().len(),
        4,
        "{joined}"
    );
    let taken = call(
        &arc,
        "network.take",
        json!({ "entries": joined["ok"]["entries"] }),
    );
    assert_eq!(taken["ok"], joined["ok"]["entries"]);
    for engine in [&arc, &mac] {
        let listed = engine.banda(&["devices", "list"]);
        assert_eq!(
            listed["ok"]["machines"].as_array().unwrap().len(),
            2,
            "{listed}"
        );
        assert_eq!(listed["ok"]["devices"][0]["id"], device);
    }

    // `banda network` shows it to whoever may read, an Agent too: the
    // machines and the devices by their names, with no key.
    let shown = mac.banda(&["network"]);
    let machines = shown["machines"].as_array().unwrap();
    assert_eq!(machines.len(), 2, "{shown}");
    assert_eq!(machines[0].get("here"), None, "{shown}");
    assert_eq!(machines[1]["name"], "m1pro");
    assert_eq!(machines[1]["here"], true);
    assert_eq!(shown["devices"][0]["name"], "Phone");
    assert_eq!(shown["devices"][0]["kind"], "phone");
    let text = shown.to_string();
    for hidden in [
        arc.host_key(),
        mac.host_key(),
        public(&phone).as_str(),
        "key",
    ] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }

    // The phone comes in at the Mac's door, by the key arc paired.
    let (mut socket, welcome) = come_in_from(mac.door(), &device, &phone, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["door"]["host_key"], mac.host_key());
    // It hears the network's machines there, in a session of their own:
    // arc first, and the Mac as the machine that answers.
    {
        let (mut hears, _) = come_in_from(mac.door(), &device, &phone, None).await;
        let members = json!({ "type": "stream", "id": 1, "method": "network.members" });
        let opened = called(&mut hears, members).await;
        assert_eq!(opened["ok"]["stream"], 1, "{opened}");
        let said = next(&mut hears).await.to_string();
        let at = |key: &str| said.find(key).unwrap_or_else(|| panic!("{said}"));
        assert!(at(arc.host_key()) < at(mac.host_key()), "{said}");
        assert_eq!(said.matches(r#""here":true"#).count(), 1, "{said}");
        assert!(said.contains(r#""name":"m1pro","here":true"#), "{said}");
    }
    // It hears the machines it reaches itself, and names no other device
    // to hear its: only a program on the machine names one.
    {
        let (mut hears, _) = come_in_from(mac.door(), &device, &phone, None).await;
        let own = json!({ "type": "stream", "id": 1, "method": "network.machines",
            "params": { "device": device["id"] } });
        assert_eq!(called(&mut hears, own).await["ok"]["stream"], 1);
        let other = json!({ "type": "stream", "id": 2, "method": "network.machines",
            "params": { "device": "01a2578b-21c3-73fd-8eab-2c3830e7fa59" } });
        say(&mut hears, other).await;
        let refused = loop {
            // The first stream's piece may come before the answer.
            let said = next(&mut hears).await;
            if said["id"] == 2 {
                break said;
            }
        };
        assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
        // With no params at all it hears its own, as before the method
        // took a device.
        say(
            &mut hears,
            json!({ "type": "stream", "id": 3, "method": "network.machines" }),
        )
        .await;
        let opened = loop {
            let said = next(&mut hears).await;
            if said["id"] == 3 {
                break said;
            }
        };
        assert_eq!(opened["ok"]["stream"], 3, "{opened}");
    }
    // A ping is this machine's go, asked on it alone: the device goes as
    // itself, by its own dial (#3043).
    {
        let (mut pings, _) = come_in_from(mac.door(), &device, &phone, None).await;
        let ping = json!({ "type": "stream", "id": 1, "method": "network.ping",
            "params": { "machine": "arc", "as_machine": true } });
        let refused = called(&mut pings, ping).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
        let said = &refused["error"]["message"];
        assert_eq!(said, "A ping is asked on this machine alone.", "{refused}");
    }

    // Removed on arc, it is let in at the Mac no more once the Mac has
    // the entry: its session there ends at once.
    arc.banda(&["devices", "remove", device.as_str().unwrap()]);
    let log = arc.banda(&["call", "network.log"]);
    call(&mac, "network.take", json!({ "entries": log["ok"] }));
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
    let (_, after) = come_in_from(mac.door(), &device, &phone, None).await;
    assert_eq!(after["reason"]["code"], "revoked", "{after}");

    // A window goes with the machine removed. A phone stays, and
    // neither the phone nor the device removed above is reported now.
    let window = mac.banda(&["devices", "add", "--self", "--key", &public(&key())]);
    let log = mac.banda(&["call", "network.log"]);
    call(&arc, "network.take", json!({ "entries": log["ok"] }));
    arc.banda(&[
        "devices",
        "add",
        "--key",
        &public(&key()),
        "--kind",
        "phone",
        "--name",
        "Other",
    ]);
    let before = logged(&arc);
    let gone = json!({ "host_key": mac.host_key() });
    call(&arc, "network.remove_machine", gone);
    let after = logged(&arc);
    let lines: Vec<_> = after
        .strip_prefix(&before)
        .unwrap()
        .lines()
        .filter(|line| line.contains("device removed"))
        .collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains(window["ok"]["id"].as_str().unwrap()));
    assert!(lines[0].contains("by=console"));

    // The Mac removed from the network keeps none of it.
    let log = arc.banda(&["call", "network.log"]);
    call(&mac, "network.take", json!({ "entries": log["ok"] }));
    let listed = mac.banda(&["devices", "list"]);
    assert_eq!(
        listed["ok"]["machines"].as_array().unwrap().len(),
        1,
        "{listed}"
    );
    assert_eq!(
        arc.banda(&["devices", "list"])["ok"]["machines"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

/// A phone paired on two machines while they were apart keeps one id as
/// they become one network. At the machine that knew it by the other, its
/// session ends with no word, as a lost one, and it comes in again by the
/// id it knows, as the phone it is now; removed, it is told so (#4698).
#[tokio::test(flavor = "multi_thread")]
async fn a_phone_paired_on_two_machines_apart_comes_in_by_either_id_once_they_are_one_network() {
    let (arc, mac) = (Engine::start(), Engine::start());
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let phone = key();
    let adds = |engine: &Engine| {
        let args = [
            "devices",
            "add",
            "--key",
            &public(&phone),
            "--name",
            "Phone",
            "--kind",
            "phone",
        ];
        engine.banda(&args)["ok"]["id"].clone()
    };
    let (by_arc, by_mac) = (adds(&arc), adds(&mac));
    let (mut at_arc, welcome) = come_in_from(arc.door(), &by_arc, &phone, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let (mut at_mac, welcome) = come_in_from(mac.door(), &by_mac, &phone, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    call(
        &arc,
        "network.take",
        json!({ "entries": joined["ok"]["entries"] }),
    );
    let stays = arc.banda(&["devices", "list"])["ok"]["devices"][0]["id"].clone();
    let (gone, at, socket) = match stays == by_arc {
        true => (by_mac, &mac, &mut at_mac),
        false => (by_arc, &arc, &mut at_arc),
    };
    // No goodbye, which would leave it refused: the connection ends.
    let last = futures::StreamExt::next(socket);
    let last = tokio::time::timeout(Duration::from_secs(10), last).await;
    let last = last.expect("its session ends");
    let said = matches!(
        last,
        Some(Ok(tokio_tungstenite::tungstenite::Message::Text(_)))
    );
    assert!(!said, "{last:?}");

    // By the id it knows, as the phone it is now, by its own key alone.
    let (mut again, welcome) = come_in_from(at.door(), &gone, &phone, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["door"]["device"], gone);
    let mine = json!({ "type": "call", "id": 1, "method": "network.mine" });
    assert_eq!(called(&mut again, mine).await["ok"]["calling"], stays);
    let (_, posing) = come_in_from(at.door(), &gone, &key(), None).await;
    assert_eq!(posing["reason"]["code"], "forbidden", "{posing}");

    // Removed, it is told so by the id it had too, at both machines.
    arc.banda(&["devices", "remove", stays.as_str().unwrap()]);
    let log = arc.banda(&["call", "network.log"]);
    call(&mac, "network.take", json!({ "entries": log["ok"] }));
    for engine in [&arc, &mac] {
        let (_, after) = come_in_from(engine.door(), &gone, &phone, None).await;
        assert_eq!(after["reason"]["code"], "revoked", "{after}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_of_the_network_comes_in_by_its_host_key_to_share_the_log_and_for_nothing_else() {
    let arc = Engine::start();
    let call =
        |method: &str, params: Value| arc.banda(&["call", method, "--params", &params.to_string()]);
    let command = banda_kernel::CommandId::new;
    let meet = |id: u64, entries: &Value| {
        json!({
            "type": "call", "id": id, "method": "network.meet",
            "params": { "entries": entries },
        })
    };
    // The device a machine is at another's door comes of its host key.
    let mac = key();
    let at_door = json!(banda_kernel::DeviceId::of_machine(&public(&mac)));

    // A machine arc does not know gets no session by that.
    let (_, unknown) = come_in_from(arc.door(), &at_door, &mac, None).await;
    assert_eq!(unknown["reason"]["code"], "forbidden", "{unknown}");

    // Admitted to the network, it comes in by its host key, from no
    // page: it says the log it has, and is answered arc's.
    let log = call(
        "network.admit",
        json!({ "host_key": public(&mac), "name": "m1pro" }),
    );
    let (mut socket, welcome) = come_in_from(arc.door(), &at_door, &mac, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["door"]["host_key"], arc.host_key());
    let met = called(&mut socket, meet(1, &log["ok"])).await;
    assert_eq!(met["ok"], log["ok"], "{met}");
    // Another key gets nothing by its ID.
    let (_, posing) = come_in_from(arc.door(), &at_door, &key(), None).await;
    assert_eq!(posing["reason"]["code"], "forbidden", "{posing}");

    // Nothing else reaches it, though the Person may: it lists no
    // device, admits no machine, reads no Project and hears no log.
    for (method, params) in [
        ("network.list", json!({})),
        ("network.log", json!({})),
        ("network.take", json!({ "entries": log["ok"] })),
        (
            "network.admit",
            json!({ "host_key": public(&key()), "name": "other" }),
        ),
        ("projects.list", json!({})),
        ("agents.send", json!({ "text": "hello" })),
    ] {
        let frame = json!({
            "type": "call", "id": 2, "method": method, "command": command(), "params": params,
        });
        let refused = called(&mut socket, frame).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{method}: {refused}");
    }
    // It is no machine arc expects for a move.
    let leave = json!({
        "type": "call", "id": 3, "method": "network.leave", "command": command(),
    });
    let refused = called(&mut socket, leave).await;
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");

    // A machine arc expects for a move shares no log: it does not sign
    // for the network.
    let made = call("projects.create", json!({ "name": "Work" }));
    let other = key();
    let expect = json!({ "key": public(&other), "name": "box", "project": made["ok"]["id"] });
    let guest = call("network.expect", expect)["ok"]["guest"]["id"].clone();
    let (mut moving, welcome) = come_in_from(arc.door(), &guest, &other, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let refused = called(&mut moving, meet(1, &log["ok"])).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    // Nor does a device, which carries the log by `network.take`.
    let phone = key();
    let added = arc.banda(&[
        "devices",
        "add",
        "--key",
        &public(&phone),
        "--name",
        "Phone",
        "--kind",
        "phone",
    ]);
    let (mut paired, welcome) = come_in_from(arc.door(), &added["ok"]["id"], &phone, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let refused = called(&mut paired, meet(1, &log["ok"])).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");

    // Removed from the network, it comes in no more.
    call(
        "network.remove_machine",
        json!({ "host_key": public(&mac) }),
    );
    let (_, after) = come_in_from(arc.door(), &at_door, &mac, None).await;
    assert_eq!(after["reason"]["code"], "forbidden", "{after}");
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

/// The Harnesses of `dir`: a default, `claude`, whose folder keeps no
/// sign-in, and Antigravity as the fallback, whose `agy login --status`
/// says that it is signed in while the file `signed-in` is there. `more`
/// ends its entry. Each time it is asked is a line of the file `asked`.
#[cfg(unix)]
fn with_antigravity(dir: &std::path::Path, more: &str) {
    use std::os::unix::fs::PermissionsExt;
    let agy = dir.join("agy");
    let script = format!(
        "#!/bin/sh\nif [ \"$1 $2\" = 'login --status' ]; then\n  echo one >> {:?}\n  \
         [ -e {:?} ] && echo 'Signed in as ann@example.com (Google OAuth).' || echo 'Not signed in.'\n  \
         exit\nfi\nexec {:?} \"$@\"\n",
        dir.join("asked"),
        dir.join("signed-in"),
        common::fake_agent(),
    );
    std::fs::write(&agy, script).unwrap();
    std::fs::set_permissions(&agy, PermissionsExt::from_mode(0o755)).unwrap();
    let listed = format!(
        "[[harness]]\nid = \"claude\"\ncommand = \"true\"\nenv = {{ CLAUDE_CONFIG_DIR = {:?} }}\n\
         [[harness]]\nid = \"antigravity\"\ncommand = {agy:?}\n{more}",
        dir.join("none"),
    );
    std::fs::write(dir.join("config/harnesses.toml"), listed).unwrap();
    let start = "[start]\naccount = \"claude\"\nfallback = \"antigravity\"\n";
    std::fs::write(dir.join("config/agents.toml"), start).unwrap();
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

/// A new Task starts on Antigravity as the fallback once it said that it is
/// signed in, asked behind the read as the default is out, and once: its
/// folder says nothing of it (#4884). A read of its limits that finds no
/// one signed in takes it back.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn antigravity_is_the_fallback_while_it_says_it_is_signed_in() {
    let dir = signed_in_as(&[]);
    with_antigravity(dir.path(), "");
    let (signed_in, asked) = (dir.path().join("signed-in"), dir.path().join("asked"));
    std::fs::write(&signed_in, "yes").unwrap();
    let engine = Engine::start_in(dir);
    let first = engine.banda(&["call", "harnesses.starts_on"])["ok"]["starts"].clone();
    assert_eq!(first["id"], "claude", "not known yet: {first}");
    assert_eq!(first["out"]["signed_out"], true, "{first}");
    let now = starts_on(&engine, "antigravity");
    assert_eq!(now["id"], "antigravity", "{now}");
    assert_eq!(now["fallback"], true, "{now}");
    let times = std::fs::read_to_string(&asked).unwrap().lines().count();
    assert_eq!(times, 1, "asked once while its answer is fresh");

    std::fs::remove_file(&signed_in).unwrap();
    engine.banda(&["call", "harnesses.limits", "--params", r#"{"read":true}"#]);
    let now = starts_on(&engine, "claude");
    assert_eq!(now["id"], "claude", "signed out: {now}");
}

/// A sign-in that ends takes the place of what Antigravity said before it:
/// a new Task starts there at once, not when that answer is old (#4884).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn antigravity_is_the_fallback_as_its_sign_in_ends() {
    let dir = signed_in_as(&[]);
    // With a home the fake says itself who is signed in, and signs in.
    let home = format!(
        "env = {{ FAKE_AGENT_HOME = {:?} }}\n[limits]\nread = false\n",
        dir.path(),
    );
    with_antigravity(dir.path(), &home);
    let engine = Engine::start_in(dir);
    let one = r#"{"harness":"antigravity"}"#;
    let account = engine.banda(&["call", "harnesses.account", "--params", one]);
    let who = &account["ok"]["account"]["signed_in_as"];
    assert_eq!(who["signed_in"], false, "{account}");
    let now = engine.banda(&["call", "harnesses.starts_on"])["ok"]["starts"].clone();
    assert_eq!(now["id"], "claude", "{now}");

    let way = r#"{"harness":"antigravity","way":"fake-browser"}"#;
    let login = engine.banda(&["call", "harnesses.login_account", "--params", way]);
    assert!(login["ok"]["login"].is_string(), "{login}");
    let now = starts_on(&engine, "antigravity");
    assert_eq!(now["id"], "antigravity", "{now}");
}

/// The last name the Person gave a login, on whichever machine, is its
/// name on every machine that holds it (ADR 0174, decision 5).
#[tokio::test(flavor = "multi_thread")]
async fn a_login_renamed_on_one_machine_is_called_so_on_the_others() {
    let arc = Engine::start_in(signed_in_as(&["work"]));
    let mac = Engine::start_in(signed_in_as(&["work"]));
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "devices.admit", admit);
    let joined = call(&mac, "devices.join", json!({ "entries": log["ok"] }));
    let taken = json!({ "entries": joined["ok"]["entries"] });
    call(&arc, "devices.take", taken);
    // Each machine reads the other's log, as the network carries it.
    let carry = || {
        for (from, to) in [(&arc, &mac), (&mac, &arc)] {
            let log = from.banda(&["call", "devices.log"]);
            call(to, "devices.take", json!({ "entries": log["ok"] }));
        }
    };
    let called = |engine: &Engine| {
        let listed = call(engine, "harnesses.accounts", json!({}));
        let work = (listed["ok"]["accounts"].as_array().into_iter().flatten())
            .find(|one| one["id"] == "claude-work")
            .cloned()
            .unwrap_or_default();
        (work["name"].clone(), work["icon"].clone())
    };
    let both = |name: &str, icon: Value| {
        let wanted = (json!(name), icon);
        let met = common::wait_for(Duration::from_secs(15), || {
            carry();
            (called(&arc) == wanted && called(&mac) == wanted).then_some(())
        });
        let (arc, mac) = (called(&arc), called(&mac));
        assert!(met.is_some(), "{name}: arc says {arc:?}, the Mac {mac:?}");
    };
    let rename = |engine: &Engine, change: Value| {
        let renamed = call(engine, "harnesses.update_account", change);
        assert!(renamed["ok"].is_object(), "{renamed}");
    };

    // The Mac names it, with an icon: arc calls it so too.
    rename(
        &mac,
        json!({ "harness": "claude-work", "name": "Ours", "icon": "team" }),
    );
    both("Ours", json!("team"));
    // Each names it apart before it hears the other: the later wins, on
    // both.
    rename(&mac, json!({ "harness": "claude-work", "name": "First" }));
    rename(&arc, json!({ "harness": "claude-work", "name": "Second" }));
    both("Second", json!("team"));
}

/// Quiet is the Person's on every machine (ADR 0181): set on one, it
/// holds on the other once they meet, and the last said holds on both.
#[tokio::test(flavor = "multi_thread")]
async fn the_person_s_quiet_set_on_one_machine_holds_on_the_other() {
    let (arc, mac) = (Engine::start(), Engine::start());
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    let taken = json!({ "entries": joined["ok"]["entries"] });
    call(&arc, "network.take", taken);
    let carry = || {
        for (from, to) in [(&arc, &mac), (&mac, &arc)] {
            let log = from.banda(&["call", "network.log"]);
            call(to, "network.take", json!({ "entries": log["ok"] }));
        }
    };
    let quieted = |engine: &Engine| {
        let said = engine.banda(&["call", "network.quieted", "--count", "1"]);
        said.get("ok").cloned().unwrap_or(said)
    };
    let until = |engine: &Engine| quieted(engine)["quiet"]["until"].clone();

    // On until turned off, set on the Mac: arc holds it as they meet.
    let set = call(&mac, "network.quiet", json!({ "until": null }));
    assert_eq!(set["ok"]["here_only"], false, "{set}");
    carry();
    let quiet = quieted(&arc);
    assert!(
        quiet["quiet"].is_object() && quiet["quiet"]["until"].is_null(),
        "{quiet}"
    );
    // Turned off on arc: off on the Mac too.
    call(&arc, "network.quiet", json!({ "until": 0 }));
    carry();
    assert_eq!(until(&mac), json!(0));
    assert_eq!(until(&arc), json!(0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_answers_the_logins_its_networks_other_machines_hold_and_it_lacks() {
    let arc = Engine::start_in(signed_in_as(&["work"]));
    let mac = Engine::start_in(signed_in_as(&["work", "home"]));
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let elsewhere =
        |engine: &Engine| call(engine, "harnesses.accounts", json!({}))["ok"]["elsewhere"].clone();
    // Alone, a machine knows no other's logins.
    assert_eq!(elsewhere(&arc), json!([]));

    // One network: each says its logins in the log they share.
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    call(
        &arc,
        "network.take",
        json!({ "entries": joined["ok"]["entries"] }),
    );

    // arc lacks `home`, which the Mac holds: it answers it, on the Mac,
    // and not `work`, which it holds itself. The Mac lacks none.
    let found = common::wait_for(Duration::from_secs(10), || {
        let found = elsewhere(&arc);
        (!found.as_array()?.is_empty()).then_some(found)
    })
    .unwrap_or_default();
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    assert_eq!(found[0]["harness"], "claude", "{found}");
    assert_eq!(found[0]["login"]["id"], "home", "{found}");
    assert_eq!(found[0]["login"]["email"], "home@example.com", "{found}");
    assert_eq!(found[0]["name"], "HOME", "{found}");
    assert_eq!(found[0]["on"], json!(["m1pro"]), "{found}");
    let log = arc.banda(&["call", "network.log"]);
    call(&mac, "network.take", json!({ "entries": log["ok"] }));
    assert_eq!(elsewhere(&mac), json!([]));
    // Under each Account of the Mac's, where else its login is held:
    // `work` on arc too, `home` not.
    let said = || call(&mac, "harnesses.accounts", json!({}))["ok"]["machines"].clone();
    let machines = common::wait_for(Duration::from_secs(10), || {
        let said = said();
        (said.as_array()?.len() == 2).then_some(said)
    })
    .unwrap_or_else(|| panic!("the Mac's accounts' machines: {}", said()));
    let of = |account: &str| {
        let mut all = machines.as_array().unwrap().iter();
        all.find(|one| one["account"] == account)
            .cloned()
            .unwrap_or_default()
    };
    assert_eq!(of("claude-work")["not_on"], json!([]), "{machines}");
    assert_eq!(of("claude-home")["on"], json!([]), "{machines}");
    assert_eq!(
        of("claude-work")["on"],
        of("claude-home")["not_on"],
        "{machines}"
    );
    assert_eq!(
        of("claude-work")["on"].as_array().map(Vec::len),
        Some(1),
        "{machines}"
    );
    // No token, folder or end travels in the log.
    let log = arc.banda(&["call", "network.log"]).to_string();
    for secret in ["refresh-", "test", "claude-home", "ends"] {
        assert!(!log.contains(secret), "{secret} in {log}");
    }
}

/// Main dials another machine by its host key through its own engine
/// (ADR 0177, decision 4): a program on the machine is answered a port of
/// its loopback, the same each time; a device at the door is refused, and
/// what it sent is in no refusal.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_program_on_the_machine_dials_another_by_its_host_key() {
    let engine = Engine::start();
    let seed = URL_SAFE_NO_PAD.encode([5u8; 32]);
    let dial = json!({
        "host_key": public(&key()),
        "relay": "https://relay.example",
        "seed": seed,
    });
    let call = || engine.banda(&["call", "network.dial", "--params", &dial.to_string()]);
    let port = call()["ok"]["port"].as_u64().expect("a port");
    assert_eq!(call()["ok"]["port"].as_u64(), Some(port), "the same port");

    let key = key();
    let paired = engine.banda(&["devices", "add", "--self", "--key", &public(&key)]);
    let (mut socket, welcome) = come_in(engine.door(), &paired["ok"]["id"], &key).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let asked = json!({ "type": "call", "id": 1, "method": "network.dial", "params": dial });
    let refused = called(&mut socket, asked).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    // The kernel's word, as the line is marked `here`.
    assert_eq!(
        refused["error"]["message"],
        "Only a program on this machine calls network.dial, as its window's main does."
    );
    assert!(!refused.to_string().contains(&seed), "{refused}");
    // So is a team's door main reached on the tailnet (#2867, path B):
    // main says it, and the page is refused it.
    let team = json!({
        "host_key": dial["host_key"],
        "door": "https://team.example.ts.net",
        "seed": seed,
        "team": { "device": paired["ok"]["id"], "name": "team" },
    });
    let said = engine.banda(&["call", "network.team_door", "--params", &team.to_string()]);
    assert_eq!(said["ok"], Value::Null, "{said}");
    let asked = json!({ "type": "call", "id": 2, "method": "network.team_door", "params": team });
    let refused = called(&mut socket, asked).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    assert!(!refused.to_string().contains(&seed), "{refused}");
    // And a dial with no relay, a device's go (#3045): no page has the
    // engine say a hello for it.
    let go = json!({ "host_key": dial["host_key"], "seed": seed });
    let asked = json!({ "type": "call", "id": 3, "method": "network.dial", "params": go });
    let refused = called(&mut socket, asked).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    assert!(!refused.to_string().contains(&seed), "{refused}");
    // Nor does a page hold a machine (#3045, PR 4a): main does.
    let asked = json!({ "type": "stream", "id": 4, "method": "network.hold", "params": go });
    let refused = called(&mut socket, asked).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    assert_eq!(
        refused["error"]["message"],
        "Only a program on this machine calls network.hold, as its window's main does."
    );
    assert!(!refused.to_string().contains(&seed), "{refused}");
    // A program's go is by a seed of a device paired here: [5; 32] is
    // none's, so it proves no one.
    let none = engine.refused(&["call", "network.dial", "--params", &go.to_string()]);
    assert_eq!(none["error"]["code"], "forbidden", "{none}");
    let said = "That seed is not the key of a device paired here.";
    assert_eq!(none["error"]["message"], said, "{none}");
    assert!(!none.to_string().contains(&seed), "{none}");
}

/// A machine that names a relay invites through it first, from any
/// network (ADR 0177, decision 5), with no door served on a tailnet.
#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_of_a_machine_with_a_relay_goes_through_it() {
    let dir = signed_in_as(&[]);
    let config = dir.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("machine.toml"),
        "relay = \"http://127.0.0.1:9\"\n",
    )
    .unwrap();
    let engine = Engine::start_in(dir);
    let made = engine.banda(&["call", "network.invite"]);
    let host_key = made["ok"]["host_key"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"));
    let read = link_of(&engine, &made);
    let secret = read["secret"].as_str().unwrap();
    assert_eq!(
        read["links"],
        json!([format!("http://127.0.0.1:9/#{host_key}.{secret}")]),
        "{read}"
    );
    let listed = engine.banda(&["call", "network.list"]);
    assert_eq!(listed["ok"]["relay"], "http://127.0.0.1:9", "{listed}");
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

/// The first file under `dir` that holds `what`.
#[cfg(unix)]
fn holding(dir: &std::path::Path, what: &[u8]) -> Option<std::path::PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = holding(&path, what) {
                return Some(found);
            }
        } else if (std::fs::read(&path).ok())
            .is_some_and(|bytes| bytes.windows(what.len()).any(|at| at == what))
        {
            return Some(path);
        }
    }
    None
}

#[cfg(unix)]
#[test]
fn an_invitation_s_receipt_keeps_no_secret_and_its_resend_makes_no_second_one() {
    let engine = Engine::start_served();
    let command = uuid::Uuid::now_v7().to_string();
    let invite = || engine.banda(&["call", "network.invite", "--command", &command]);
    let made = invite();
    assert!(made["ok"]["id"].is_string(), "{made}");
    assert!(
        made["ok"]["secret"].is_null() && made["ok"]["links"].is_null(),
        "{made}"
    );
    // Said again, as a cut connection does, it is the same invitation.
    assert_eq!(invite()["ok"], made["ok"]);
    // Read by its maker, it is kept nowhere written.
    let secret = secret_of(&engine, &made);
    let found = holding(engine.dir.path(), secret.as_bytes());
    assert!(found.is_none(), "the secret is in {found:?}");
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

/// #5168: the relay lets a member's device dial the network's other
/// machines, so their doors are what refuses it: a `hello` by its own key,
/// true as it is, proves no device there, and that machine lists none.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_members_device_is_refused_at_the_networks_other_machines() {
    let (arc, mac) = (Engine::start_served(), Engine::start_served());
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])["ok"].clone()
    };
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let entries = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": entries }));
    call(
        &arc,
        "network.take",
        json!({ "entries": joined["entries"] }),
    );

    let phone = key();
    let (_, device, _session) = a_member_comes_in(&arc, &phone).await;
    // The Mac has all arc says since.
    let entries = call(&arc, "network.log", json!({}));
    call(&mac, "network.take", json!({ "entries": entries }));
    let (_, goodbye) = come_in_from(mac.door(), &device, &phone, Some(BROWSER)).await;
    assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    let listed = |engine: &Engine| call(engine, "network.list", json!({}))["devices"].to_string();
    assert!(listed(&arc).contains(&public(&phone)));
    assert!(!listed(&mac).contains(&public(&phone)));
}

/// A Person's own machine, and a laptop of theirs that is in its network
/// and asks at another machine's door (#2771).
#[cfg(unix)]
struct Hers {
    machine: Engine,
    laptop: Ed25519KeyPair,
    /// The laptop's session on her machine.
    own: Socket,
}

#[cfg(unix)]
impl Hers {
    /// A machine just set up, of the Person `person`, as one restored or
    /// begun anew by them has their ID and a host key of its own.
    async fn set_up(person: &Value) -> Hers {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        std::fs::create_dir_all(&state).unwrap();
        let owner = json!({ "person": person }).to_string();
        std::fs::write(state.join("owner.json"), owner).unwrap();
        let (machine, laptop) = (Engine::start_served_in(dir), key());
        let add = json!({
            "key": public(&laptop), "name": "Ann's laptop", "kind": "browser", "origin": BROWSER,
        })
        .to_string();
        let device = machine.banda(&["call", "network.add", "--params", &add])["ok"].clone();
        let (own, welcome) =
            come_in_from(machine.door(), &device["id"], &laptop, Some(BROWSER)).await;
        assert_eq!(welcome["type"], "welcome", "{welcome}");
        Hers {
            machine,
            laptop,
            own,
        }
    }

    /// Her laptop asks at `engine`'s door by the invitation of `secret`,
    /// and her machine is asked for its word on the challenge the door
    /// gave.
    async fn asks(&mut self, engine: &Engine, secret: &str) -> (Socket, Value) {
        let holds = |nonce: &str| proof(secret, nonce, &self.laptop);
        let (socket, challenge, asked) = ask_bringing(
            engine.door(),
            &self.laptop,
            "Ann's laptop",
            Some(&holds),
            true,
        )
        .await;
        assert_eq!(asked["network"], true, "{asked}");
        let at = json!({ "nonce": challenge["nonce"], "host_key": challenge["host_key"] });
        let vouch = json!({ "type": "call", "id": 1, "method": "network.vouch", "params": at });
        let vouched = called(&mut self.own, vouch).await;
        assert!(vouched["ok"]["sig"].is_string(), "{vouched}");
        (socket, vouched["ok"].clone())
    }

    /// What `engine`'s door says once her laptop brought its network by
    /// the invitation of `secret`.
    async fn comes_in(&mut self, engine: &Engine, secret: &str) -> Value {
        let (mut socket, fresh) = self.asks(engine, secret).await;
        brings(&mut socket, &fresh).await
    }
}

/// What the door says to `brought`, a network a device brings.
#[cfg(unix)]
async fn brings(socket: &mut Socket, brought: &Value) -> Value {
    say(socket, json!({ "type": "network", "brought": brought })).await;
    next(socket).await
}

/// #2771: a member's device that brings its own Banda's network comes in
/// as the Person she is there, once her own machine says of this very
/// connection that the device is hers now, at a door that asks. Her log alone, or a word her
/// machine gave for an earlier connection, lets in no one.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_comes_in_as_herself_by_her_own_machine_s_fresh_word() {
    let engine = Engine::start_asking();
    let ann = json!(banda_kernel::PersonId::new());
    let mut hers = Hers::set_up(&ann).await;
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Ann"}"#,
    ]);
    let secret = secret_of(&engine, &made);

    let (mut socket, earlier) = hers.asks(&engine, &secret).await;
    let alone = json!({ "entries": earlier["entries"] });
    let refused = brings(&mut socket, &alone).await;
    assert_eq!(refused["reason"]["message"], NETWORK_UNREAD, "{refused}");
    let (mut socket, fresh) = hers.asks(&engine, &secret).await;
    let refused = brings(&mut socket, &earlier).await;
    assert_eq!(refused["reason"]["message"], NETWORK_UNREAD, "{refused}");
    assert_ne!(fresh["sig"], earlier["sig"]);
    let members = || engine.banda(&["call", "members.list"])["ok"].clone();
    assert_eq!(members().as_array().unwrap().len(), 1, "no one came in");

    let paired = hers.comes_in(&engine, &secret).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    let members = members();
    let came = members.as_array().unwrap().iter();
    let member = came.clone().find(|one| one["role"] == "member").unwrap();
    assert_eq!(member["person"], ann, "{members}");

    // A program on her machine is no device: it is given no word.
    let at = json!({ "nonce": public(&key()), "host_key": engine.host_key() }).to_string();
    let refused = (hers.machine).refused(&["call", "network.vouch", "--params", &at]);
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
}

/// #5175: a Person whose ID this machine knows by another network is
/// refused, and an admin reads it on the invitation: once they free the ID
/// and let the device in, it comes in by that same invitation as that
/// Person, and the network from before no more. By another invitation the
/// ID stays shut, freed or not.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_admin_lets_a_person_in_anew_by_the_invitation_they_were_refused_by() {
    let engine = Engine::start_asking();
    let ann = json!(banda_kernel::PersonId::new());
    let (mut first, mut anew) = (Hers::set_up(&ann).await, Hers::set_up(&ann).await);
    let asks = |method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])["ok"].clone()
    };
    let invite = || {
        let made = engine.banda(&[
            "call",
            "network.invite",
            "--params",
            r#"{"role":"member","name":"Ann"}"#,
        ]);
        (made["ok"]["id"].clone(), secret_of(&engine, &made))
    };
    let unread = |refused: &Value| {
        assert_eq!(refused["reason"]["message"], NETWORK_UNREAD, "{refused}");
    };

    let (_, secret) = invite();
    let paired = first.comes_in(&engine, &secret).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    let out = json!({ "person": ann });
    asks("members.remove", out.clone());

    let (id, secret) = invite();
    unread(&anew.comes_in(&engine, &secret).await);
    let claimed = json!([{ "invitation": id, "person": ann }]);
    assert_eq!(asks("network.list", json!({}))["claimed"], claimed);
    assert_eq!(asks("members.known", out.clone()), json!({ "name": "Ann" }));
    asks("members.free", out.clone());
    unread(&anew.comes_in(&engine, &secret).await);
    let (_, another) = invite();
    unread(&anew.comes_in(&engine, &another).await);
    asks("network.let_in", json!({ "id": id, "person": ann }));
    let paired = anew.comes_in(&engine, &secret).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    let members = asks("members.list", json!({}));
    let came = members.as_array().unwrap().iter();
    let member = came.clone().find(|one| one["role"] == "member").unwrap();
    assert_eq!(member["person"], ann, "{members}");

    // Her ID is the new network's now.
    asks("members.remove", out);
    let (_, secret) = invite();
    unread(&first.comes_in(&engine, &secret).await);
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
        let members = engine.banda(&["call", "members.list"])["ok"].clone();
        let one = (members.as_array().unwrap().iter()).find(|one| one["name"] == name);
        let person = one.expect("the one invited")["person"].clone();
        let made = json!({ "person": person, "role": role }).to_string();
        engine.banda(&["call", "members.role", "--params", &made]);
    }
    let (session, welcome) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    session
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

/// A machine's own settings are changed by an owner or an admin, those it
/// keeps for its owner by the owner alone; a member changes none of them,
/// and a viewer nothing (P1-1, #4198). `settings.read` says so of the
/// machine's in the words a change is refused with.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_machine_s_settings_are_changed_by_its_owner_and_its_admins() {
    let engine = Engine::start_served();
    let admin_only = only_an_admin(&machine_name(&engine));
    let mut admin = comes_in_as(&engine, "admin", "Ada").await;
    let mut member = comes_in_as(&engine, "member", "Ann").await;
    let mut viewer = comes_in_as(&engine, "viewer", "Vic").await;

    // The machine's (agents.toml's `start`), the Person's copy (its
    // `enter`), the screen's (look.toml's `sound`), and the keys.
    let machine = json!({ "file": "agents.toml", "key": "start.account", "value": "\"work\"" });
    let shared = json!({ "file": "agents.toml", "key": "enter", "value": "\"queue\"" });
    let device = json!({ "file": "look.toml", "key": "sound.volume", "value": "0.25" });
    let bind = json!({ "key": "Ctrl+Alt+F9", "action": "column.maximize" });
    let read = json!({ "file": "agents.toml" });
    let start = json!({ "role": "account", "harness": null });
    let owners_own = [
        ("settings.set", shared.clone()),
        ("settings.set", device.clone()),
        (
            "settings.reset",
            json!({ "file": "look.toml", "key": "sound.volume" }),
        ),
        (
            "settings.rename",
            json!({ "file": "agents.toml", "key": "enter", "to": "rings" }),
        ),
        ("keys.bind", bind.clone()),
        ("keys.free", json!({ "key": "Ctrl+Alt+F9" })),
        ("keys.reset", json!({ "key": "Ctrl+Alt+F9" })),
        ("keys.set_mod", json!({ "keys": "Alt+Super" })),
    ];
    // The harnesses module writes the machine's too: no such Harness is
    // here, so an admin passes the door to be answered `invalid`.
    let harnesses = [
        (
            "harnesses.update_account",
            json!({ "harness": "claude", "name": "Ours" }),
        ),
        (
            "harnesses.set_models",
            json!({ "harness": "claude", "models": ["opus"] }),
        ),
    ];
    let machines: Vec<_> = [
        ("settings.set", machine.clone()),
        ("harnesses.set_start", start.clone()),
    ]
    .into_iter()
    .chain(harnesses.clone())
    .collect();

    // A member: nothing of them; a viewer: nothing.
    let said = commanded(&mut member, "settings.read", None, read.clone()).await;
    assert_eq!(said["ok"]["refused"], admin_only, "{said}");
    refuses(&mut member, &machines, &admin_only).await;
    refuses(&mut member, &owners_own, ONLY_THE_OWNER).await;
    let said = commanded(&mut viewer, "settings.read", None, read.clone()).await;
    assert_eq!(said["ok"]["refused"], ONLY_READS, "{said}");
    refuses(&mut viewer, &machines, ONLY_READS).await;
    refuses(&mut viewer, &owners_own, ONLY_READS).await;
    // An admin: nothing of the owner's own.
    refuses(&mut admin, &owners_own, ONLY_THE_OWNER).await;

    // Nothing refused was written.
    let get = |file: &str, key: &str| {
        let asked = json!({ "file": file, "key": key }).to_string();
        let said = engine.banda(&["call", "settings.get", "--params", &asked]);
        let said = said["ok"]
            .as_str()
            .unwrap_or_else(|| panic!("{file} {key}: {said}"));
        said.to_owned()
    };
    assert!(!get("agents.toml", "start.account").contains("work"));
    assert!(!get("agents.toml", "enter").contains("queue"));
    assert!(!get("look.toml", "sound.volume").contains("0.25"));
    assert!(!get("keys.toml", "binds").contains("Ctrl+Alt+F9"));
    assert!(!get("keys.toml", "mod").contains("Super"));

    // An admin changes the machine's; the owner changes each.
    let said = commanded(&mut admin, "settings.read", None, read.clone()).await;
    assert!(said["ok"]["refused"].is_null(), "{said}");
    let set = commanded(&mut admin, "settings.set", None, machine).await;
    assert!(set["error"].is_null(), "{set}");
    assert!(get("agents.toml", "start.account").contains("work"));
    let set = commanded(&mut admin, "harnesses.set_start", None, start).await;
    assert!(set["error"].is_null(), "{set}");
    assert!(!get("agents.toml", "start.account").contains("work"));
    for (method, params) in &harnesses {
        let said = commanded(&mut admin, method, None, params.clone()).await;
        assert_ne!(said["error"]["code"], "forbidden", "{method}: {said}");
    }
    let owners = engine.banda(&["call", "settings.read", "--params", &read.to_string()]);
    assert!(owners["ok"]["refused"].is_null(), "{owners}");
    for (method, params) in [
        ("settings.set", shared),
        ("settings.set", device),
        ("keys.bind", bind),
    ] {
        let done = engine.banda(&["call", method, "--params", &params.to_string()]);
        assert!(done["error"].is_null(), "{method}: {done}");
    }
    assert!(get("agents.toml", "enter").contains("queue"));
    assert!(get("look.toml", "sound.volume").contains("0.25"));
    assert!(get("keys.toml", "binds").contains("Ctrl+Alt+F9"));
    // The mod moves the binds with it, so it comes last; ⌘ alone is no mod on a Mac.
    let moved = engine.banda(&[
        "call",
        "keys.set_mod",
        "--params",
        r#"{"keys":"Alt+Super"}"#,
    ]);
    assert!(moved["error"].is_null(), "{moved}");
    assert!(get("keys.toml", "mod").contains("Alt+Super"));
}

/// `settings.may` says a change of a key refused in the words its change
/// is refused with, and only there, for each who changes it: the owner on
/// the machine and in a tab of theirs, which changes nothing of the
/// machine's own window's, an admin, who changes nothing of the owner's
/// own, a member and a viewer (#4198).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn settings_may_says_a_change_refused_where_it_is_refused() {
    let engine = Engine::start_served();
    let machine = machine_name(&engine);
    let admin_only = only_an_admin(&machine);
    // A device of the owner's own: an invitation of theirs with no role.
    let made = engine.banda(&["call", "network.invite"]);
    let secret = secret_of(&engine, &made);
    let phone = key();
    let device = invited_in(&engine, &secret, &phone, "The owner's phone").await;
    let (mut tab, welcome) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let mut admin = comes_in_as(&engine, "admin", "Ada").await;
    let mut member = comes_in_as(&engine, "member", "Ann").await;
    let mut viewer = comes_in_as(&engine, "viewer", "Vic").await;

    // A key of each class, and what it is set to.
    let keys = [
        ("machine", "agents.toml", "start.account", "\"work\""),
        ("shared", "agents.toml", "enter", "\"queue\""),
        ("device", "look.toml", "sound.volume", "0.25"),
    ];
    for file in ["agents.toml", "look.toml"] {
        let ask = json!({ "file": file }).to_string();
        let owners = engine.banda(&["call", "settings.may", "--params", &ask]);
        assert_eq!(
            owners["ok"],
            json!({}),
            "the owner on the machine: {owners}"
        );
    }
    let its_window =
        format!("This belongs to the window on {machine}: change it in Banda's app there.");
    let refused = |who: &str, class: &str| match (who, class) {
        ("viewer", _) => json!(ONLY_READS),
        ("member", "machine") => json!(&admin_only),
        ("member" | "admin", "shared" | "device") => json!(ONLY_THE_OWNER),
        ("tab", "device") => json!(&its_window),
        _ => Value::Null,
    };
    for (who, session) in [
        ("tab", &mut tab),
        ("admin", &mut admin),
        ("member", &mut member),
        ("viewer", &mut viewer),
    ] {
        for (class, file, key, value) in keys {
            let may = commanded(session, "settings.may", None, json!({ "file": file })).await;
            let set = json!({ "file": file, "key": key, "value": value });
            let done = commanded(session, "settings.set", None, set).await;
            assert_eq!(
                may["ok"][class],
                refused(who, class),
                "{who}, {class}: {may}"
            );
            assert_eq!(
                done["error"]["message"],
                refused(who, class),
                "{who}, {class}: {done}"
            );
        }
    }
    // A key's class is its table's, however the key is written.
    let quoted = json!({ "file": "keys.toml", "key": "\"mod\"", "value": "\"Alt\"" });
    let done = commanded(&mut tab, "settings.set", None, quoted).await;
    assert_eq!(done["error"]["message"], its_window, "{done}");
    let unknown = commanded(&mut tab, "settings.may", None, json!({ "file": "no.toml" })).await;
    assert_eq!(unknown["error"]["code"], "not_found", "{unknown}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_person_an_admin_invited_with_a_role_and_their_own_devices_stand_as_them_until_they_are_out()
 {
    let engine = Engine::start_served();
    let admin_only = only_an_admin(&machine_name(&engine));
    let phone = key();
    let (ann, device, mut session) = a_member_comes_in(&engine, &phone).await;

    // She reads; the machine's own is an admin's, and so is bringing a
    // Person to it.
    let read = commanded(&mut session, "members.list", None, json!({})).await;
    let mine = (read["ok"].as_array().unwrap().iter()).find(|one| one["you"] == true);
    assert_eq!(mine.expect("her own entry")["person"], ann, "{read}");
    let refused = commanded(&mut session, "network.list", None, json!({})).await;
    assert_eq!(refused["error"]["message"], admin_only, "{refused}");
    // A ping goes to another machine as an admin's go does (#3043).
    let ping = json!({ "type": "stream", "id": 1, "method": "network.ping",
        "params": { "machine": "devbox" } });
    let refused = called(&mut session, ping).await;
    assert_eq!(refused["error"]["message"], admin_only, "{refused}");
    let offered = json!({ "role": "viewer" });
    let refused = commanded(&mut session, "network.invite", None, offered).await;
    assert_eq!(refused["error"]["message"], admin_only, "{refused}");
    // The machine's own settings she reads, told she may not change them,
    // in the words a change of them is refused with; the owner is told
    // nothing.
    let file = json!({ "file": "machine.toml" });
    let read = commanded(&mut session, "settings.read", None, file.clone()).await;
    assert_eq!(read["ok"]["refused"], admin_only, "{read}");
    let set = json!({ "file": "machine.toml", "key": "name", "value": "\"hers\"" });
    let refused = commanded(&mut session, "settings.set", None, set).await;
    assert_eq!(
        refused["error"]["message"], read["ok"]["refused"],
        "{refused}"
    );
    let owners = engine.banda(&["call", "settings.read", "--params", &file.to_string()]);
    assert!(owners["ok"]["refused"].is_null(), "{owners}");

    // An invitation is its maker's to drop, and one with a role an
    // admin's: not hers, the owner's; hers, she drops.
    let owners = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Cy"}"#,
    ]);
    let id = json!({ "id": owners["ok"]["id"] });
    let refused = commanded(&mut session, "network.uninvite", None, id.clone()).await;
    assert_eq!(refused["error"]["message"], admin_only, "{refused}");
    let owners = engine.banda(&["call", "network.invite"]);
    let id = json!({ "id": owners["ok"]["id"] });
    let refused = commanded(&mut session, "network.uninvite", None, id).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    let mine = commanded(&mut session, "network.invite", None, json!({})).await;
    let id = json!({ "id": mine["ok"]["id"] });
    let dropped = commanded(&mut session, "network.uninvite", None, id).await;
    assert!(dropped["error"].is_null(), "{dropped}");

    // Her own invitation, with no role, lets in a device of hers, which
    // stands as her and brings nobody new.
    let made = commanded(&mut session, "network.invite", None, json!({})).await;
    let theirs = secret_in(&mut session, &made).await;
    let laptop = key();
    let second = invited_in(&engine, &theirs, &laptop, "Ann's laptop").await;
    let listed = engine.banda(&["devices", "list"]);
    let devices = listed["ok"]["devices"].as_array().unwrap();
    for id in [&device, &second] {
        let one = devices.iter().find(|one| one["id"] == *id);
        assert_eq!(one.expect("listed")["person"], ann, "{listed}");
    }
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    assert_eq!(members.as_array().unwrap().len(), 2, "{members}");
    let (mut other, welcome) = come_in_from(engine.door(), &second, &laptop, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let refused = commanded(&mut other, "network.list", None, json!({})).await;
    assert_eq!(refused["error"]["message"], admin_only, "{refused}");
    // Her own part she reads, and nothing of the owner's: her devices,
    // and the invitation that let her second one in (#4105).
    let ours = commanded(&mut other, "network.mine", None, json!({})).await["ok"].clone();
    let field = |read: &Value, name: &str| -> Vec<Value> {
        let devices = read["devices"].as_array().unwrap().iter();
        devices.map(|one| one[name].clone()).collect()
    };
    assert_eq!(
        field(&ours, "id"),
        [device.clone(), second.clone()],
        "{ours}"
    );
    let used = json!([{ "invitation": made["ok"]["id"], "device": second }]);
    assert_eq!(ours["invited"], used, "{ours}");
    let shown = commanded(&mut other, "network.shown", None, json!({})).await["ok"].clone();
    assert_eq!(
        field(&shown, "name"),
        ["Ann's phone", "Ann's laptop"],
        "{shown}"
    );
    let owners = engine.banda(&["call", "network.mine"])["ok"].clone();
    assert!(!owners.to_string().contains("Ann's"), "{owners}");

    // Taken out, her devices' sessions end: as no member's, or as removed
    // devices, whichever the door hears of first. They come in no more.
    let out = json!({ "person": ann }).to_string();
    engine.banda(&["call", "members.remove", "--params", &out]);
    let late = commanded(&mut session, "members.list", None, json!({})).await;
    assert_eq!(late["type"], "goodbye", "{late}");
    let code = late["reason"]["code"].as_str();
    assert!(matches!(code, Some("forbidden" | "revoked")), "{late}");
    let gone = || {
        let listed = engine.banda(&["devices", "list"]);
        let devices = listed["ok"]["devices"].as_array()?.clone();
        devices.iter().all(|one| one["person"] != ann).then_some(())
    };
    common::wait_for(Duration::from_secs(10), gone).expect("her devices removed");
    let (_, goodbye) = come_in_from(engine.door(), &second, &laptop, Some(BROWSER)).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
}

/// A Person removes a device of their own, and no other: whose it is, the
/// Person their session is signed in as says (#4121).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_person_removes_their_own_device_and_no_other() {
    let engine = Engine::start_served();
    let laptop = json!({ "key": public(&key()), "name": "Laptop", "kind": "browser" });
    let owners = engine.banda(&["call", "network.add", "--params", &laptop.to_string()]);
    let owners = owners["ok"]["id"].clone();
    let (ann, phone, mut session) = a_member_comes_in(&engine, &key()).await;
    let made = commanded(&mut session, "network.invite", None, json!({})).await;
    let theirs = secret_in(&mut session, &made).await;
    let tablet = key();
    let second = invited_in(&engine, &theirs, &tablet, "Ann's tablet").await;
    let (mut other, welcome) = come_in_from(engine.door(), &second, &tablet, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Cy"}"#,
    ]);
    let cys = invited_in(&engine, &secret_of(&engine, &made), &key(), "Cy's phone").await;
    let remove = |device: &Value| json!({ "device": device });

    // The device she asks from is said, and kept: removed, it would shut
    // her out (#4158). Her session goes on, as what follows asks on it.
    let mine = commanded(&mut session, "network.mine", None, json!({})).await;
    assert_eq!(mine["ok"]["calling"], phone, "{mine}");
    assert_eq!(mine["ok"]["removable"], json!([second]), "{mine}");
    let said = commanded(&mut session, "network.remove_own", None, remove(&phone)).await;
    assert_eq!(said["ok"], json!({ "removed": "this_device" }), "{said}");

    // The owner's device and Cy's are not hers, and stay.
    for device in [&owners, &cys] {
        let said = commanded(&mut session, "network.remove_own", None, remove(device)).await;
        assert_eq!(said["ok"], json!({ "removed": "not_yours" }), "{said}");
    }
    // Her second one she removes: its session ends, and it comes in no
    // more. Removed again, it is gone.
    let said = commanded(&mut session, "network.remove_own", None, remove(&second)).await;
    assert_eq!(said["ok"], json!({ "removed": "removed" }), "{said}");
    let late = commanded(&mut other, "members.list", None, json!({})).await;
    assert_eq!(late["type"], "goodbye", "{late}");
    let (_, goodbye) = come_in_from(engine.door(), &second, &tablet, Some(BROWSER)).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
    let said = commanded(&mut session, "network.remove_own", None, remove(&second)).await;
    assert_eq!(said["ok"], json!({ "removed": "gone" }), "{said}");
    let log = logged(&engine);
    let id = format!("device={}", second.as_str().unwrap());
    let by = format!("by={}", phone.as_str().unwrap());
    for event in ["device paired", "device removed"] {
        let mut lines = log
            .lines()
            .filter(|line| line.contains(event) && line.contains(&id));
        let line = lines.next().unwrap_or_else(|| panic!("missing {event}"));
        assert!(lines.next().is_none(), "repeated {event}");
        assert!(line.contains(&by) && line.contains("Ann's tablet"));
        assert!(!line.contains(&public(&tablet)) && !line.contains(&theirs));
    }
    let names = || {
        let listed = engine.banda(&["devices", "list"]);
        let devices = listed["ok"]["devices"].as_array().unwrap().iter();
        devices.map(|one| one["name"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(), ["Laptop", "Ann's phone", "Cy's phone"]);

    // The owner removes their own by it too.
    let said = engine.banda(&[
        "call",
        "network.remove_own",
        "--params",
        &remove(&owners).to_string(),
    ]);
    assert_eq!(said["ok"], json!({ "removed": "removed" }), "{said}");
    assert_eq!(names(), ["Ann's phone", "Cy's phone"]);
    // The owner, from no device, may remove every one (#4169).
    let listed = engine.banda(&["call", "network.list"])["ok"].clone();
    assert_eq!(listed["removable"], json!([phone, cys]), "{listed}");
    // And makes the recovery phrase, which no other admin does (#4210).
    assert_eq!(listed["makes_recovery"], true, "{listed}");

    // An admin who is not the owner may remove the members' devices, but
    // not the one in use, by `network.remove` neither (#4169).
    let admin = json!({ "person": ann, "role": "admin" }).to_string();
    engine.banda(&["call", "members.role", "--params", &admin]);
    let listed = commanded(&mut session, "network.list", None, json!({})).await;
    assert_eq!(listed["ok"]["removable"], json!([cys]), "{listed}");
    assert_eq!(listed["ok"]["makes_recovery"], false, "{listed}");
    let refused = commanded(&mut session, "network.remove", None, remove(&phone)).await;
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
    assert_eq!(names(), ["Ann's phone", "Cy's phone"]);

    // A viewer removes nothing, their own neither.
    let viewer = json!({ "person": ann, "role": "viewer" }).to_string();
    engine.banda(&["call", "members.role", "--params", &viewer]);
    let mine = commanded(&mut session, "network.mine", None, json!({})).await;
    assert_eq!(mine["ok"]["removable"], json!([]), "{mine}");
    let refused = commanded(&mut session, "network.remove_own", None, remove(&phone)).await;
    assert_eq!(refused["error"]["message"], ONLY_READS, "{refused}");
}

/// The viewer role is not given out yet (#3418): a viewer is only made of
/// a member, whom an admin lowers, which lets them reach nothing they did
/// not before. Nobody who is no member here becomes one by any road, as
/// `banda` or as an Agent.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_is_only_made_of_a_member_an_admin_lowers() {
    let engine = start_with_an_agent();
    let (ann, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap();
    // The owner's own Agent, an admin's, in a Project they trust.
    assert_eq!(made["ok"]["trusted"], json!(true), "{made}");
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    engine.banda(&["call", "agents.send", "--project", work, "--params", &hello]);
    let shells = engine.dir.path().join("shells.json");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&shells).ok()?).ok();
    let shells = common::wait_for(Duration::from_secs(30), read).expect("a session opened");
    let as_agent = |args: &[&str]| {
        let mut agent = banda(&engine.dir, args);
        for name in ["BANDA_TOKEN", "BANDA_ENGINE"] {
            agent.env(name, shells["session"][name].as_str().unwrap());
        }
        let said = agent.output().unwrap();
        assert!(!said.status.success(), "{said:?}");
        refusal(&said.stderr)
    };
    let viewer = |person: &Value| json!({ "person": person, "role": "viewer" }).to_string();
    let offer = r#"{"role":"viewer","name":"Cy"}"#;
    let nobody = json!(banda_kernel::PersonId::new());

    // An admin invites no viewer, and gives a Person who is none here no
    // role; an Agent does neither, and lowers no member.
    let refused = engine.refused(&["call", "network.invite", "--params", offer]);
    assert_eq!(
        refused["error"]["message"],
        "The viewer role is not given out yet: an invitation brings a member or an admin.",
        "{refused}"
    );
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    let refused = engine.refused(&["call", "members.role", "--params", &viewer(&nobody)]);
    assert_eq!(refused["error"]["code"], "not_found", "{refused}");
    for (method, params) in [
        ("network.invite", offer.to_owned()),
        ("members.role", viewer(&nobody)),
        ("members.role", viewer(&ann)),
    ] {
        let refused = as_agent(&["call", method, "--params", &params]);
        assert_eq!(refused["error"]["code"], "forbidden", "{method}: {refused}");
    }
    let roles = || {
        let members = engine.banda(&["call", "members.list"])["ok"].clone();
        let members = members.as_array().unwrap().iter();
        members.map(|one| one["role"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(roles(), ["admin", "member"]);

    // An admin lowers Ann: she reads, and changes nothing.
    let made = commanded(&mut session, "network.invite", None, json!({})).await;
    let secret = secret_in(&mut session, &made).await;
    let lowered = engine.banda(&["call", "members.role", "--params", &viewer(&ann)]);
    assert_eq!(lowered["ok"]["role"], "viewer", "{lowered}");
    let read = commanded(&mut session, "members.list", None, json!({})).await;
    assert!(read["ok"].is_array(), "{read}");
    let hello = json!({ "harness": "fake", "text": "hello" });
    let refused = commanded(&mut session, "agents.send", Some(work), hello).await;
    assert_eq!(
        refused["error"]["message"], "A viewer of this machine reads, and changes nothing.",
        "{refused}"
    );
    // Her list offers her no Task to archive, delete, pin, close or
    // reopen (P1-11, #3425).
    let listed = commanded(&mut session, "agents.tasks", Some(work), json!({})).await;
    let none = json!({
        "archive": false, "delete": false, "pin": false, "close": false, "reopen": false,
    });
    assert_eq!(listed["ok"]["tasks"][0]["can"], none, "{listed}");
    assert_eq!(listed["ok"]["tasks"][0]["manages"], false, "{listed}");
    // Nor does she bring in a device of her own, by an invitation made
    // as a member either.
    let id = json!({ "id": made["ok"]["id"] });
    for (method, params) in [("network.invite", json!({})), ("network.invitation", id)] {
        let refused = commanded(&mut session, method, None, params).await;
        assert_eq!(
            refused["error"]["message"], "A viewer reads here and invites no one.",
            "{method}: {refused}"
        );
    }
    let laptop = key();
    let holds = |nonce: &str| proof(&secret, nonce, &laptop);
    let (mut socket, _, asked) =
        ask_invited(engine.door(), &laptop, "Ann's laptop", Some(&holds)).await;
    assert_eq!(asked["type"], "asked", "{asked}");
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    let listed = engine.banda(&["devices", "list"]).to_string();
    assert!(!listed.contains(&public(&laptop)), "{listed}");

    // Taken out, she is no member to lower.
    let out = json!({ "person": ann }).to_string();
    engine.banda(&["call", "members.remove", "--params", &out]);
    let refused = engine.refused(&["call", "members.role", "--params", &viewer(&ann)]);
    assert_eq!(refused["error"]["code"], "not_found", "{refused}");
    assert_eq!(roles(), ["admin"]);
}

/// What `src/viewer.tsv` says is no viewer's, where it names this test, and
/// the methods above `Read` for what they answer or do (#3418).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_is_answered_no_secret_and_has_no_work_done() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    // A Codex whose sign-in prints its code and waits.
    let cli = dir.path().join("codex");
    let script = "#!/bin/sh\n[ \"$1\" = login ] || { echo codex-cli 0.166.0; exit; }\n\
                  echo open https://sign-in.example and give ABCD-1234\nexec sleep 60\n";
    std::fs::write(&cli, script).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let list = format!(
        "[[harness]]\nid = \"codex\"\ncommand = {:?}\n\
         args = [\"--key=sk-in-the-file\"]\n\
         env = {{ FAKE_AGENT_HOME = {:?} }}\n\
         cli = {{ program = {:?}, variable = \"CODEX_PATH\" }}\n",
        common::fake_agent(),
        home,
        cli,
    );
    std::fs::write(config.join("harnesses.toml"), list).unwrap();
    let engine = Engine::start_served_in(dir);
    let admin_only = only_an_admin(&machine_name(&engine));
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let (ann, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let role = |role: &str| {
        let role = json!({ "person": ann, "role": role }).to_string();
        engine.banda(&["call", "members.role", "--params", &role]);
    };

    // The owner signs in, and a Problem is kept.
    let way = r#"{"harness":"codex","way":"device-code"}"#;
    let running = engine.banda(&["call", "harnesses.login_account", "--params", way]);
    let login = running["ok"]["login"].clone();
    assert!(login.is_string(), "{running}");
    let broke = r#"{"source":"engine","kind":"panic","message":"it broke"}"#;
    let kept = engine.banda(&["call", "problems.record", "--params", broke]);
    let problem = json!({ "fingerprint": kept["ok"]["fingerprint"] });

    let file = json!({ "file": "harnesses.toml" });
    let codex = json!({ "harness": "codex" });
    let one = json!({ "login": login });

    // A member, who runs programs as the machine's user, is answered all
    // but the sign-in, which an admin runs.
    let read = commanded(&mut session, "settings.get", None, file.clone()).await;
    assert!(read["ok"].as_str().unwrap().contains("sk-in-the-file"));
    for method in ["harnesses.list", "harnesses.accounts"] {
        let read = commanded(&mut session, method, None, json!({})).await;
        assert!(read.to_string().contains("sk-in-the-file"), "{read}");
    }
    let read = commanded(&mut session, "problems.problem", None, problem.clone()).await;
    assert_ne!(read["ok"]["logs"], json!([]), "{read}");
    let status = commanded(
        &mut session,
        "harnesses.account_status",
        None,
        codex.clone(),
    )
    .await;
    assert!(status["ok"]["login"].is_null(), "{status}");
    let owners = engine.banda(&[
        "call",
        "harnesses.account_status",
        "--params",
        &codex.to_string(),
    ]);
    assert_eq!(owners["ok"]["login"]["login"], login, "{owners}");
    let refused = commanded(&mut session, "harnesses.login_status", None, one.clone()).await;
    assert_eq!(refused["error"]["message"], admin_only, "{refused}");
    let task = json!({ "thread": "01a28400-0000-7000-8000-000000000000" });
    let told = commanded(&mut session, "agents.told", Some(&work), task.clone()).await;
    assert_eq!(told["error"]["code"], "not_found", "{told}");

    role("viewer");
    let told = commanded(&mut session, "agents.told", Some(&work), task).await;
    assert_eq!(
        told["error"]["message"], "What a Task's session was told is for those who work here.",
        "{told}"
    );
    for (method, project, params) in [
        ("settings.get", None, file),
        ("harnesses.account_profiles", None, json!({})),
        ("harnesses.account_status", None, codex.clone()),
        ("harnesses.setup", None, codex.clone()),
        ("harnesses.login_status", None, one.clone()),
        (
            "apps.look",
            None,
            json!({ "git": "https://example.invalid/app" }),
        ),
        ("screen.windows", None, json!({})),
        ("sharing.state", None, json!({})),
        ("problems.find_issues", None, json!({ "words": "" })),
        ("browser.snapshot", Some(work.as_str()), json!({ "tab": 1 })),
        (
            "browser.screenshot",
            Some(work.as_str()),
            json!({ "tab": 1 }),
        ),
        (
            "browser.wait_for",
            Some(work.as_str()),
            json!({ "tab": 1, "text": "x" }),
        ),
        (
            "agents.preview_visual",
            Some(work.as_str()),
            json!({ "html": "<p>Hi</p>" }),
        ),
        (
            "agents.packed",
            Some(work.as_str()),
            json!({ "move": "one", "at": 0 }),
        ),
    ] {
        let refused = commanded(&mut session, method, project, params).await;
        assert_eq!(
            refused["error"]["message"], ONLY_READS,
            "{method}: {refused}"
        );
    }
    for (method, params) in [
        ("harnesses.login_watch", one),
        ("harnesses.setup_watch", codex.clone()),
        ("network.unmet", json!({})),
    ] {
        let watch = json!({ "type": "stream", "id": 1, "method": method, "params": params });
        let refused = called(&mut session, watch).await;
        assert_eq!(
            refused["error"]["message"], ONLY_READS,
            "{method}: {refused}"
        );
    }

    // What a viewer reads, without the part that is not theirs.
    let read = commanded(&mut session, "problems.problem", None, problem.clone()).await;
    assert_eq!(read["ok"]["problem"]["message"], "it broke", "{read}");
    assert_eq!(read["ok"]["logs"], json!([]), "{read}");
    assert!(read["ok"]["checkout"].is_null(), "{read}");
    for method in ["harnesses.list", "harnesses.accounts"] {
        let read = commanded(&mut session, method, None, json!({})).await;
        assert!(read.to_string().contains("codex"), "{read}");
        assert!(!read.to_string().contains("sk-in-the-file"), "{read}");
    }

    // A server of the Project's, with what its Person typed after it: a
    // viewer is told its program, and one who works here its words.
    let serve = home.join("serve.js");
    let listens = "require('net').createServer().listen(0, '127.0.0.1')\n\
                   setTimeout(() => process.exit(), 60000)\n";
    std::fs::write(&serve, listens).unwrap();
    let mut server = Command::new("node")
        .args([serve.as_os_str(), "sk-typed-after".as_ref()])
        .envs(banda_kernel::project_env(work.parse().unwrap()))
        .spawn()
        .unwrap();
    let named = servers_of(&mut session, &work).await;
    let follow = json!({ "type": "stream", "id": 2, "method": "terminal.ports", "project": work });
    let mut streamed = called(&mut session, follow).await.to_string();
    while !streamed.contains("serve.js") {
        streamed = next(&mut session).await.to_string();
    }
    role("member");
    let whole = servers_of(&mut session, &work).await;
    server.kill().unwrap();
    server.wait().unwrap();
    assert_eq!(named, ["serve.js"]);
    assert!(!streamed.contains("sk-typed-after"), "{streamed}");
    assert_eq!(whole, ["serve.js sk-typed-after"]);
}

/// The programs of `project`'s servers as `session` is told them, once
/// one is found.
#[cfg(unix)]
async fn servers_of(session: &mut Socket, project: &str) -> Vec<String> {
    for _ in 0..100 {
        let said = commanded(session, "terminal.servers", Some(project), json!({})).await;
        let found: Vec<String> = (said["ok"]["servers"].as_array().into_iter().flatten())
            .map(|one| one["program"].as_str().unwrap_or_default().to_owned())
            .collect();
        if !found.is_empty() {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no server of {project} was found");
}

/// One who only reads is answered of this machine alone (#3418): neither
/// the others of its network, nor its devices, nor the logins held there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_is_answered_of_this_machine_alone() {
    let arc = Engine::start_served_in(signed_in_as(&["work"]));
    let mac = Engine::start_in(signed_in_as(&["work", "home"]));
    let call = |engine: &Engine, method: &str, params: Value| {
        engine.banda(&["call", method, "--params", &params.to_string()])
    };
    let admit = json!({ "host_key": mac.host_key(), "name": "m1pro" });
    let log = call(&arc, "network.admit", admit);
    let joined = call(&mac, "network.join", json!({ "entries": log["ok"] }));
    let taken = json!({ "entries": joined["ok"]["entries"] });
    call(&arc, "network.take", taken);
    let laptop = json!({ "key": public(&key()), "name": "Laptop", "kind": "browser" });
    call(&arc, "network.add", laptop);
    let (ann, _, mut session) = a_member_comes_in(&arc, &key()).await;

    // A member is answered of the others too, once the Mac's logins are
    // read, but of no login to add, an admin's (#5526), nor of devices
    // that are not theirs.
    common::wait_for(Duration::from_secs(10), || {
        let read = call(&arc, "harnesses.accounts", json!({}))["ok"].clone();
        let home = read["elsewhere"][0]["login"]["id"] == "home";
        (home && read["machines"] != json!([])).then_some(())
    });
    let read = commanded(&mut session, "harnesses.accounts", None, json!({})).await["ok"].clone();
    assert_eq!(read["elsewhere"], json!([]), "{read}");
    assert_ne!(read["machines"], json!([]), "{read}");
    let shown = commanded(&mut session, "network.shown", None, json!({})).await["ok"].clone();
    assert_eq!(
        shown["machines"].as_array().map(Vec::len),
        Some(2),
        "{shown}"
    );
    // Of the devices, her own alone: the owner's Laptop is not hers (#4105).
    let devices = shown["devices"].to_string();
    assert!(
        devices.contains("Ann's phone") && !devices.contains("Laptop"),
        "{shown}"
    );

    let lower = json!({ "person": ann, "role": "viewer" });
    call(&arc, "members.role", lower);
    let read = commanded(&mut session, "harnesses.accounts", None, json!({})).await["ok"].clone();
    assert_eq!(read["accounts"][0]["id"], "claude-work", "{read}");
    assert_eq!(read["elsewhere"], json!([]), "{read}");
    assert_eq!(read["machines"], json!([]), "{read}");
    let shown = commanded(&mut session, "network.shown", None, json!({})).await["ok"].clone();
    assert_eq!(
        shown["machines"].as_array().map(Vec::len),
        Some(1),
        "{shown}"
    );
    assert_eq!(shown["machines"][0]["here"], true, "{shown}");
    assert_eq!(shown["devices"], json!([]), "{shown}");
    let follow = json!({ "type": "stream", "id": 1, "method": "network.members" });
    assert_eq!(called(&mut session, follow).await["ok"]["stream"], 1);
    let said = next(&mut session).await.to_string();
    assert_eq!(said.matches(r#""host_key""#).count(), 1, "{said}");
    assert!(said.contains(arc.host_key()), "{said}");
}

/// One who only reads is told the Accounts by their names, never their
/// addresses, and reads the Project's files, `.env` among them, but none
/// of the repository's own (#3418; Roma, 2026-12-17).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_is_told_accounts_by_name_and_reads_no_repositorys_own_file() {
    let engine = Engine::start_served_in(signed_in_as(&["work"]));
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let folder = std::path::PathBuf::from(made["ok"]["folder"].as_str().unwrap());
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    std::fs::write(folder.join(".git/config"), "the repository's").unwrap();
    std::fs::write(folder.join(".env"), "the Project's").unwrap();
    let (ann, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let read = |path: &str| json!({ "path": path });
    let bytes = |path: &str| json!({ "path": path, "use": "file" });

    let signed = commanded(&mut session, "harnesses.sign_ins", None, json!({})).await;
    assert_eq!(
        signed["ok"][0]["login"]["email"], "work@example.com",
        "{signed}"
    );
    for path in [".git/config", ".env"] {
        let text = commanded(&mut session, "files.read", Some(&work), read(path)).await;
        assert!(text["ok"].is_object(), "{path}: {text}");
        let given = commanded(&mut session, "bytes.issue", Some(&work), bytes(path)).await;
        assert!(given["ok"]["token"].is_string(), "{path}: {given}");
    }

    let lower = json!({ "person": ann, "role": "viewer" }).to_string();
    engine.banda(&["call", "members.role", "--params", &lower]);
    let signed = commanded(&mut session, "harnesses.sign_ins", None, json!({})).await;
    assert_eq!(signed["ok"][0]["login"]["id"], "work", "{signed}");
    assert!(!signed.to_string().contains("work@example.com"), "{signed}");
    let text = commanded(&mut session, "files.read", Some(&work), read(".env")).await;
    assert!(text["ok"].is_object(), "{text}");
    let given = commanded(&mut session, "bytes.issue", Some(&work), bytes(".env")).await;
    assert!(given["ok"]["token"].is_string(), "{given}");
    for (method, params) in [
        ("files.read", read(".git/config")),
        ("bytes.issue", bytes(".git/config")),
    ] {
        let refused = commanded(&mut session, method, Some(&work), params).await;
        let said = refused["error"]["message"].as_str().unwrap_or_default();
        assert!(
            said.contains("the repository's own folder"),
            "{method}: {refused}"
        );
    }
}

/// The machine's log is every Person's: one who only reads is told of it
/// what their window shows, and the facts of their own device (#3418).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_is_told_of_the_machines_log_what_their_own_window_shows() {
    let engine = start_with_an_agent();
    let (work, _, as_agent) = a_task(&engine);
    let call = |method: &str, params: Value| {
        let said = engine.banda(&["call", method, "--params", &params.to_string()]);
        assert!(said.get("ok").is_some(), "{method}: {said}");
        said["ok"].clone()
    };
    let phone = key();
    let (ann, device, mut hers) = a_member_comes_in(&engine, &phone).await;

    // The owner, Ann and the Agent each open a Pane; a setting changes,
    // and a Problem is kept.
    let pane = json!({ "project": work, "kind": "files.tree", "args": {} });
    call("workspaces.open", pane.clone());
    let opened = commanded(&mut hers, "workspaces.open", None, pane).await;
    assert!(opened["ok"]["pane"].is_string(), "{opened}");
    let asked = r#"{"kind":"files.tree","args":{"dir":"."}}"#;
    as_agent(&["call", "workspaces.open_pane", "--params", asked]);
    let set = json!({ "file": "machine.toml", "key": "name", "value": "\"desk\"" });
    call("settings.set", set);
    let broke = json!({ "source": "engine", "kind": "panic", "message": "it broke" });
    call("problems.record", broke);
    call("members.role", json!({ "person": ann, "role": "viewer" }));

    let (mut session, welcome) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": welcome["machine"], "after": 0 });
    let followed = called(&mut session, follow).await;
    assert_eq!(followed["ok"]["subscription"], 1, "{followed}");
    // The last fact a viewer is told ends the reading.
    let last = call("projects.create", json!({ "name": "Last" }))["id"].clone();
    let mut heard = Vec::new();
    while heard
        .last()
        .is_none_or(|event: &Value| event["payload"]["project"] != last)
    {
        heard.push(next(&mut session).await["event"].clone());
    }
    let told = |module: &str, kind: &str| {
        let of = |event: &Value| event["module"] == module && event["kind"] == kind;
        heard.iter().any(of)
    };
    assert!(told("problems", "recorded"), "{heard:?}");
    assert!(told("workspaces", "pane.asked"), "{heard:?}");
    // Of the arrangements, her own device's alone.
    let panes = |event: &&Value| event["module"] == "workspaces" && event["kind"] != "pane.asked";
    let arranged: Vec<_> = heard.iter().filter(panes).collect();
    let by_hers = |event: &&Value| event["payload"]["device"] == device;
    assert!(!arranged.is_empty(), "{heard:?}");
    assert!(arranged.iter().all(by_hers), "{arranged:?}");
    for module in ["settings", "members", "network"] {
        let of = |event: &Value| event["module"] == module;
        assert!(!heard.iter().any(of), "{module}: {heard:?}");
    }
}

/// A member backs up a Project of theirs to their own phrase, kept on
/// this machine: it opens by their words and not by the owner's (#3049).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_backs_up_a_project_of_theirs_to_their_own_phrase() {
    let engine = Engine::start_served();
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let made = commanded(
        &mut session,
        "projects.create",
        None,
        json!({ "name": "Ann's" }),
    )
    .await;
    let project = made["ok"]["id"].clone();
    assert!(project.is_string(), "{made}");
    let ask = |method: &str, params: Value| json!({ "type": "call", "id": 1, "method": method, "params": params });
    let words = |shown: &Value| {
        let words = shown["words"].as_array().unwrap().iter();
        words
            .map(|one| one.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let shown = called(&mut session, ask("network.phrase", json!({}))).await;
    let keep = json!({ "recipient": shown["ok"]["recipient"] });
    let kept = commanded(&mut session, "network.keep_phrase", None, keep).await;
    assert!(kept.get("error").is_none(), "{kept}");
    let hers = words(&shown["ok"]);
    let owners = engine.banda(&["call", "network.phrase"]);
    let keep = json!({ "recipient": owners["ok"]["recipient"] }).to_string();
    engine.banda(&["call", "network.keep_phrase", "--params", &keep]);
    let theirs = words(&owners["ok"]);

    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("ann.banda");
    let backup = json!({ "project": project, "to": file });
    let backed = called(&mut session, ask("projects.backup", backup)).await;
    assert!(backed["ok"]["size"].is_number(), "{backed}");
    let peek = |words: &str| json!({ "from": file, "phrase": words }).to_string();
    let read = engine.banda(&["call", "projects.peek", "--params", &peek(&hers)]);
    assert_eq!(read["ok"]["name"], "Ann's", "{read}");
    let refused = engine.refused(&["call", "projects.peek", "--params", &peek(&theirs)]);
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
}

/// A member connects a Harness account of their own on a team's machine,
/// kept for them in its entry (ADR 0179, decision 18): in a folder Banda
/// makes, never one already on the machine, and never as the machine's
/// start.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_connects_an_account_of_their_own() {
    let dir = signed_in_as(&[]);
    let listed = "[[harness]]\nid = \"claude\"\ncommand = \"true\"\n";
    std::fs::write(dir.path().join("config/harnesses.toml"), listed).unwrap();
    let engine = Engine::start_served_in(dir);
    let (ann, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let mine = json!({ "harness": "claude", "id": "anns", "name": "Ann's" });
    let made = commanded(&mut session, "harnesses.connect_account", None, mine).await;
    assert_eq!(made["ok"]["person"], ann, "{made}");
    let folder = std::env::temp_dir();
    let theirs = json!({ "harness": "claude", "id": "theirs", "folder": folder });
    let refused = commanded(&mut session, "harnesses.connect_account", None, theirs).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");

    let start = json!({ "role": "account", "harness": "anns" }).to_string();
    let refused = engine.refused(&["call", "harnesses.set_start", "--params", &start]);
    assert_eq!(refused["error"]["code"], "invalid", "{refused}");
    // The owner's is the machine's, as every entry before.
    let work = json!({ "harness": "claude", "id": "work", "name": "Work" }).to_string();
    let made = engine.banda(&["call", "harnesses.connect_account", "--params", &work]);
    assert!(made["ok"].get("person").is_none(), "{made}");
}

/// A member changes the account kept for them, and no other (ADR 0179,
/// decision 18): renames it, turns it off and removes it, reads its
/// sign-in, and is refused the machine's. Theirs on is where their new
/// Tasks start; the owner's start where the machine's do.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_changes_their_own_account_and_starts_on_it() {
    let dir = signed_in_as(&[]);
    let listed = "[[harness]]\nid = \"claude\"\ncommand = \"true\"\n";
    std::fs::write(dir.path().join("config/harnesses.toml"), listed).unwrap();
    let engine = Engine::start_served_in(dir);
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let mine = json!({ "harness": "claude", "id": "anns", "name": "Ann's" });
    let made = commanded(&mut session, "harnesses.connect_account", None, mine).await;
    assert_eq!(made["ok"]["id"], "anns", "{made}");
    let ask = |method: &str, params: Value| json!({ "type": "call", "id": 1, "method": method, "params": params });

    let starts = called(&mut session, ask("harnesses.starts_on", json!({}))).await;
    assert_eq!(starts["ok"]["starts"]["default"], "anns", "{starts}");
    let owners = engine.banda(&["call", "harnesses.starts_on"]);
    assert_eq!(owners["ok"]["starts"]["default"], "claude", "{owners}");

    let rename = |id: &str| json!({ "harness": id, "name": "Mine" });
    let renamed = commanded(
        &mut session,
        "harnesses.update_account",
        None,
        rename("anns"),
    )
    .await;
    assert_eq!(renamed["ok"]["name"], "Mine", "{renamed}");
    let refused = commanded(
        &mut session,
        "harnesses.update_account",
        None,
        rename("claude"),
    )
    .await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    let gone = ask("harnesses.login_status", json!({ "login": "none" }));
    let refused = called(&mut session, gone).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");

    let off = json!({ "harness": "anns", "enabled": false });
    let turned = commanded(&mut session, "harnesses.update_account", None, off).await;
    assert!(turned.get("error").is_none(), "{turned}");
    let starts = called(&mut session, ask("harnesses.starts_on", json!({}))).await;
    assert_eq!(starts["ok"]["starts"]["default"], "claude", "{starts}");
    let removed = commanded(
        &mut session,
        "harnesses.remove_account",
        None,
        json!({ "harness": "anns" }),
    )
    .await;
    assert!(removed.get("error").is_none(), "{removed}");
    let refused = commanded(
        &mut session,
        "harnesses.remove_account",
        None,
        json!({ "harness": "claude" }),
    )
    .await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
}

/// A member reads who is signed in to the account kept for them, as its
/// page shows it, with nothing of the machine's environment, and is
/// refused the machine's (#5522).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_reads_who_is_signed_in_to_their_own_account_alone() {
    let dir = signed_in_as(&[]);
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let listed = format!(
        "[[harness]]\nid = \"claude\"\ncommand = {:?}\nenv = {{ FAKE_AGENT_HOME = {:?}, A_KEY = \"the-owners-key\" }}\n",
        common::fake_agent(),
        home,
    );
    std::fs::write(dir.path().join("config/harnesses.toml"), listed).unwrap();
    let engine = Engine::start_served_in(dir);
    let (ann, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let mine = json!({ "harness": "claude", "id": "anns", "name": "Ann's" });
    let made = commanded(&mut session, "harnesses.connect_account", None, mine).await;
    assert_eq!(made["ok"]["id"], "anns", "{made}");
    let of = |id: &str| json!({ "type": "call", "id": 1, "method": "harnesses.account", "params": { "harness": id } });
    // One kept for another member.
    let file = engine.dir.path().join("config/harnesses.toml");
    let entries = std::fs::read_to_string(&file).unwrap();
    let anothers = format!(
        "{entries}\n[[harness]]\nid = \"bobs\"\nof = \"claude\"\nperson = \"{}\"\n",
        banda_kernel::PersonId::new(),
    );
    std::fs::write(&file, anothers).unwrap();
    let list = || engine.banda(&["call", "harnesses.accounts"])["ok"].clone();
    let read = common::wait_for(Duration::from_secs(10), || {
        (list()["accounts"].as_array()?.len() == 3).then(list)
    });
    assert!(read.unwrap().get("refused").is_none(), "the owner's all");
    // Her list says which are not hers to change, in the words a change is
    // refused with.
    let ask = json!({ "type": "call", "id": 1, "method": "harnesses.accounts" });
    let told = called(&mut session, ask.clone()).await["ok"]["refused"].clone();
    assert_eq!(told["accounts"], json!(["claude", "bobs"]), "{told}");
    assert_eq!(told["adds"], true, "{told}");
    let refused = called(&mut session, of("claude")).await;
    assert_eq!(told["why"], refused["error"]["message"], "{refused}");

    let read = called(&mut session, of("anns")).await;
    assert!(read["ok"]["account"].is_object(), "{read}");
    assert!(!read.to_string().contains("the-owners-key"), "{read}");
    // One that is not there is refused as the machine's is.
    for not_hers in ["claude", "bobs", "nobodys"] {
        let refused = called(&mut session, of(not_hers)).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    }
    // The owner reads both, and how each signs in in a terminal.
    for any in ["claude", "anns"] {
        let harness = json!({ "harness": any }).to_string();
        let read = engine.banda(&["call", "harnesses.account", "--params", &harness]);
        assert!(read.to_string().contains("the-owners-key"), "{read}");
    }
    // A viewer changes none, one kept for them from before neither.
    let lower = json!({ "person": ann, "role": "viewer" }).to_string();
    engine.banda(&["call", "members.role", "--params", &lower]);
    let told = called(&mut session, ask).await["ok"]["refused"].clone();
    assert_eq!(
        told["accounts"],
        json!(["claude", "anns", "bobs"]),
        "{told}"
    );
    assert_eq!(told["adds"], false, "{told}");
}

/// A Person keeps a GitHub token of their own, replaces it and lets it go,
/// and reads whether they keep one: another Person's is not theirs to
/// read, and no Agent keeps one, an admin's in a Project they trust
/// neither (ADR 0179, decisions 18 and 21; #2950).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_person_keeps_a_github_token_of_their_own_and_no_agent_does() {
    let engine = start_with_an_agent();
    let token = json!({ "token": "ghp_owners" }).to_string();
    let kept = engine.banda(&["call", "harnesses.github_keep", "--params", &token]);
    assert!(kept["ok"].is_string(), "{kept}");
    let owners = || engine.banda(&["call", "harnesses.github_kept"])["ok"].clone();
    assert_eq!(owners(), json!(true));

    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let asks = |id: u64| json!({ "type": "call", "id": id, "method": "harnesses.github_kept" });
    assert_eq!(called(&mut session, asks(1)).await["ok"], json!(false));
    let mine = json!({ "token": "ghp_anns" });
    let kept = commanded(&mut session, "harnesses.github_keep", None, mine).await;
    assert!(kept["ok"].is_string(), "{kept}");
    assert_eq!(called(&mut session, asks(2)).await["ok"], json!(true));
    let gone = commanded(&mut session, "harnesses.github_forget", None, json!(null)).await;
    assert!(gone.get("error").is_none(), "{gone}");
    assert_eq!(called(&mut session, asks(3)).await["ok"], json!(false));
    assert_eq!(owners(), json!(true), "the owner's stays theirs");

    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap();
    assert_eq!(made["ok"]["trusted"], json!(true), "{made}");
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    engine.banda(&["call", "agents.send", "--project", work, "--params", &hello]);
    let agent = its_agent(&engine);
    for args in [
        &["call", "harnesses.github_kept"][..],
        &["call", "harnesses.github_keep", "--params", &token],
    ] {
        let refused = agent(args);
        assert!(!refused.status.success(), "{refused:?}");
        // No pass reaches them: the door refuses it before the module does.
        assert_eq!(refusal(&refused.stderr)["error"]["code"], "forbidden");
    }
}

/// What the machine kept for a member goes as they are removed (#4643):
/// their account, signed out after, and their GitHub token. The owner's
/// stay.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn what_was_kept_for_a_member_goes_as_they_are_removed() {
    let dir = signed_in_as(&[]);
    let (home, secrets) = (dir.path().join("home"), dir.path().join("state/secrets"));
    std::fs::create_dir_all(&home).unwrap();
    let signed_in = home.join("signed-in");
    std::fs::write(&signed_in, "yes").unwrap();
    let listed = format!(
        "[[harness]]\nid = \"claude\"\ncommand = {:?}\nenv = {{ FAKE_AGENT_HOME = {:?} }}\n",
        common::fake_agent(),
        home,
    );
    std::fs::write(dir.path().join("config/harnesses.toml"), listed).unwrap();
    let engine = Engine::start_served_in(dir);
    let (ann, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let token = json!({ "token": "test-owner" }).to_string();
    engine.banda(&["call", "harnesses.github_keep", "--params", &token]);
    let mine = json!({ "token": "test-ann" });
    let kept = commanded(&mut session, "harnesses.github_keep", None, mine).await;
    assert!(kept["ok"].is_string(), "{kept}");
    let work = json!({ "harness": "claude", "id": "work", "name": "Work" }).to_string();
    engine.banda(&["call", "harnesses.connect_account", "--params", &work]);
    let hers = json!({ "harness": "claude", "id": "anns", "name": "Ann's" });
    let made = commanded(&mut session, "harnesses.connect_account", None, hers).await;
    assert_eq!(made["ok"]["person"], ann, "{made}");
    // Off, it is let go of all the same.
    let off = json!({ "harness": "anns", "enabled": false });
    commanded(&mut session, "harnesses.update_account", None, off).await;
    let accounts = || -> Vec<Value> {
        let listed = engine.banda(&["call", "harnesses.list"])["ok"].clone();
        let listed = listed.as_array().unwrap().iter();
        listed.map(|one| one["id"].clone()).collect()
    };
    assert_eq!(accounts(), ["claude", "work", "anns"]);
    let of_ann = format!("github.{}", ann.as_str().unwrap());
    let hers_kept = || {
        let files = std::fs::read_dir(&secrets).unwrap();
        files
            .map(|one| one.unwrap().file_name().into_string().unwrap())
            .any(|name| name.starts_with(&of_ann))
    };
    assert!(hers_kept());

    let out = json!({ "person": ann }).to_string();
    engine.banda(&["call", "members.remove", "--params", &out]);
    let gone = common::wait_for(Duration::from_secs(20), || {
        (!hers_kept() && !signed_in.exists() && accounts() == ["claude", "work"]).then_some(())
    });
    assert!(gone.is_some(), "{:?}", accounts());
    let owners = engine.banda(&["call", "harnesses.github_kept"]);
    assert_eq!(owners["ok"], json!(true), "the owner's stays theirs");

    // That her ID is freed for one who comes back removes nothing anew.
    std::fs::write(&signed_in, "yes").unwrap();
    engine.banda(&["call", "members.free", "--params", &out]);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(signed_in.exists());
}

/// A member's turn holds the GitHub token they keep of their own, and the
/// owner's turn in the same Task does not (#2950).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_members_own_github_token_goes_to_their_turns_alone() {
    let engine = start_with_an_agent();
    let made = r#"{"name":"Work","trusted":true}"#;
    let made = engine.banda(&["call", "projects.create", "--params", made]);
    let work = made["ok"]["id"].as_str().unwrap();
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let mine = json!({ "token": "test-ann" });
    let kept = commanded(&mut session, "harnesses.github_keep", None, mine).await;
    assert!(kept["ok"].is_string(), "{kept}");

    // The Agent's word in `sent`'s turn, once it ended.
    let said = |sent: &Value| {
        let params = json!({ "thread": sent["ok"]["task"] }).to_string();
        let read = || {
            let view = engine.banda(&[
                "call",
                "agents.task",
                "--project",
                work,
                "--params",
                &params,
            ]);
            let of_turn = |item: &&Value| item["turn"] == sent["ok"]["turn"];
            (view["ok"]["items"].as_array()?.iter().filter(of_turn))
                .filter_map(|item| item["body"]["text"].as_str())
                .find(|text| text.starts_with("Token "))
                .map(str::to_owned)
        };
        common::wait_for(Duration::from_secs(30), read).expect("the Agent answered")
    };
    let asks = json!({ "harness": "fake", "text": "which token" });
    let sent = commanded(&mut session, "agents.send", Some(work), asks).await;
    assert_eq!(said(&sent), "Token test-ann", "{sent}");
    let asks = json!({ "thread": sent["ok"]["task"], "text": "which token" }).to_string();
    let sent = engine.banda(&["call", "agents.send", "--project", work, "--params", &asks]);
    assert_eq!(said(&sent), "Token none of a test's", "{sent}");
}

/// The frames `socket` hears up to the first `done` says is the last.
#[cfg(unix)]
async fn heard_until(socket: &mut Socket, done: impl Fn(&Value) -> bool) -> Vec<Value> {
    let mut heard = vec![next(socket).await];
    while !done(heard.last().unwrap()) {
        heard.push(next(socket).await);
    }
    heard
}

/// The facts among `frames`.
#[cfg(unix)]
fn facts(frames: Vec<Value>) -> Vec<Value> {
    let events = frames.into_iter().filter(|frame| frame["type"] == "event");
    events.map(|frame| frame["event"].clone()).collect()
}

/// The marks a Person makes of a Task are told to them alone, on each
/// device of theirs: no member and no viewer hears another's, from before
/// they came or as it is made, and an Agent hears its Person's until
/// another writes in its Task (#3425).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_persons_marks_of_a_task_are_told_to_no_one_else() {
    let engine = start_with_an_agent();
    let (work, task, _) = a_task(&engine);
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        let answer = engine.banda(&["call", method, "--project", &work, "--params", &params]);
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer
    };
    // The marks among the facts, each by its kind and whose it is.
    let marks = |events: &[Value]| -> Vec<(String, Value)> {
        let of = events.iter().map(|event| {
            let kind = event["kind"].as_str().unwrap().to_owned();
            (kind, event["payload"]["person"].clone())
        });
        of.filter(|(kind, person)| kind != "thread.stands" && !person.is_null())
            .collect()
    };
    let marked = |title: &str| {
        let one = json!({ "thread": task });
        owner("agents.read", one.clone());
        owner("agents.unread", one.clone());
        owner("agents.later", json!({ "thread": task, "after": "1h" }));
        owner("agents.wake", one.clone());
        owner("agents.pin", json!({ "thread": task, "pinned": true }));
        let mine = json!({ "thread": task, "mine": true });
        owner("agents.archive", mine.clone());
        owner("agents.unarchive", mine);
        // Everyone's, by which each knows it heard all before it.
        owner("agents.rename", json!({ "thread": task, "title": title }));
    };
    marked("Said");

    // A second device of the owner's, a member and a viewer, who come in
    // after the first marks and hear the next as they are made.
    let phone = key();
    let secret = secret_of(&engine, &engine.banda(&["devices", "invite"]));
    let device = invited_in(&engine, &secret, &phone, "Roma's phone").await;
    let (mut second, _) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    let mut ann = comes_in_as(&engine, "member", "Ann").await;
    let mut vic = comes_in_as(&engine, "viewer", "Vic").await;
    let follow = json!({ "type": "subscribe", "id": 9, "project": work, "after": 0 });
    for session in [&mut second, &mut ann, &mut vic] {
        let answered = called(session, follow.clone()).await;
        assert_eq!(answered["ok"]["subscription"], 9, "{answered}");
    }
    marked("Said again");
    let heard = async |session: &mut Socket, last: &str| {
        let renamed = |frame: &Value| frame["event"]["payload"]["title"] == last;
        facts(heard_until(session, renamed).await)
    };
    let all = heard(&mut second, "Said again").await;
    let theirs = marks(&all);
    let mut kinds: Vec<&str> = theirs.iter().map(|(kind, _)| &kind[7..]).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let every = [
        "archived",
        "later",
        "pinned",
        "seen",
        "unarchived",
        "unseen",
        "woke",
    ];
    assert_eq!(kinds, every, "the owner, on another device");
    for (who, session) in [("a member", &mut ann), ("a viewer", &mut vic)] {
        let said = heard(session, "Said again").await;
        assert_eq!(marks(&said), [], "{who}");
        let stands = |event: &&Value| event["kind"] == "thread.stands";
        assert!(said.iter().any(|event| stands(&event)), "{who} is cued");
    }

    // An Agent of a Task only the owner wrote in hears theirs, as it
    // follows on and calls nothing.
    let mut follow = agents_command(&engine)(&["follow", "--project", &work]);
    let mut follow = follow.stdout(Stdio::piped()).spawn().unwrap();
    let lines = BufReader::new(follow.stdout.take().unwrap()).lines();
    let mut told = lines.map(|line| serde_json::from_str::<Value>(&line.unwrap()).unwrap());
    let mut agents = |title: &str| {
        let mut said = Vec::new();
        for event in &mut told {
            let last = event["payload"]["title"] == title;
            said.push(event);
            if last {
                break;
            }
        }
        marks(&said)
    };
    assert_eq!(agents("Said again"), theirs);
    // Ann marks for herself, and writes in it: her mark is no one else's
    // to hear, and the Agent hears no one's.
    let calls = [
        ("agents.read", json!({ "thread": task })),
        ("agents.send", json!({ "task": task, "text": "hello" })),
    ];
    let mut hers = Vec::new();
    for (id, (method, params)) in calls.into_iter().enumerate() {
        let command = banda_kernel::CommandId::new();
        let call = json!({ "type": "call", "id": id, "method": method,
            "project": work, "command": command, "params": params });
        say(&mut ann, call).await;
        hers.extend(heard_until(&mut ann, |frame| frame["id"] == id).await);
    }
    let turn = hers.last().unwrap()["ok"]["turn"].clone();
    let seen = marks(&facts(hers));
    assert!(
        seen.iter().any(|(kind, _)| kind == "thread.seen"),
        "{seen:?}"
    );
    let ended = || {
        let latest = listed(&owner("agents.tasks", json!({})), &task)["latest"].clone();
        (latest["turn"] == turn && latest["state"] == "done").then_some(())
    };
    common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");
    marked("Said last");
    assert_eq!(agents("Said last"), [], "two wrote to it now");
    let vics = heard(&mut vic, "Said last").await;
    assert_eq!(marks(&vics), [], "a viewer");
    follow.kill().unwrap();
    follow.wait().unwrap();
}

/// What waits for each Person comes to their window in one stream,
/// `calls.inbox` (P4-5b, #4967), as they read it themselves: Ann's marks of
/// a Task say the owner's stream nothing at all, not even its row again,
/// and a turn of it says its row to each, with their own marks alone.
/// Each list says which Apps' lists it carries. What a Project's Tasks do
/// and the pull requests they link come only after its list. An Agent is sent to `tasks`.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_persons_inbox_says_their_own_lists_and_nothing_of_anothers_marks() {
    let engine = start_with_an_agent();
    let (work, task, _) = a_task(&engine);
    let phone = key();
    let secret = secret_of(&engine, &engine.banda(&["devices", "invite"]));
    let device = invited_in(&engine, &secret, &phone, "Roma's phone").await;
    let (mut owner, _) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    let (her, _, mut ann) = a_member_comes_in(&engine, &key()).await;
    let inbox = json!({ "type": "stream", "id": 7, "method": "calls.inbox" });
    let piece = |frame: &Value| frame["data"].clone();
    let is = |kind: &'static str| move |frame: &Value| frame["data"]["type"] == kind;
    // What the Apps say beside the lists, as they say it.
    let of = |module: &'static str| move |frame: &Value| frame["data"]["module"] == module;
    let beside = |frame: &Value| is("doing")(frame) || of("terminal")(frame) || of("pulls")(frame);
    let ours = |frame: &Value| frame["data"]["project"] == json!(work);
    let list_of = |module: &'static str| {
        move |frame: &Value| {
            let says = ours(frame) && is("listed")(frame) && of(module)(frame);
            says.then(|| piece(frame)["list"].clone())
        }
    };
    let calls_of = list_of("terminal");
    for session in [&mut owner, &mut ann] {
        let opened = called(session, inbox.clone()).await;
        assert_eq!(opened["ok"]["stream"], 7, "{opened}");
        // Each Project's list, each saying which Apps' lists it carries,
        // then that they are all, then what its Tasks do and its
        // terminals call for now.
        let first = heard_until(session, is("whole")).await;
        let says_takes = |frame: &Value| {
            !is("listed")(frame) && !is("whole")(frame)
                || frame["data"]["takes"] == json!(["agents", "terminal", "pulls"])
        };
        assert!(first.iter().all(says_takes), "{first:?}");
        let (whole, lists) = first.split_last().unwrap();
        assert!(
            (lists.iter()).all(|frame| is("listed")(frame) || beside(frame)),
            "{first:?}"
        );
        let listed = (lists.iter().map(piece))
            .find(|listed| listed["project"] == json!(work) && listed["module"] == "agents")
            .unwrap_or_else(|| panic!("{first:?}"));
        assert!(
            (listed["list"]["tasks"].as_array().unwrap().iter()).any(|row| row["id"] == task),
            "{listed}"
        );
        let projects = piece(whole)["projects"].clone();
        assert!(
            projects.as_array().unwrap().contains(&json!(work)),
            "{projects}"
        );
        let works = |frame: &Value| is("doing")(frame) && ours(frame);
        let pulls_of = list_of("pulls");
        let mut said = first;
        while !(said.iter().any(works)
            && said.iter().any(|frame| calls_of(frame).is_some())
            && said.iter().any(|frame| pulls_of(frame).is_some()))
        {
            said.push(next(session).await);
        }
        let calls = said.iter().find_map(calls_of);
        assert_eq!(calls, Some(json!({ "terminals": [] })), "none calls yet");
        let at = |is: &dyn Fn(&Value) -> bool| said.iter().position(is).unwrap();
        let linked = at(&|frame| pulls_of(frame).is_some());
        assert_eq!(pulls_of(&said[linked]).unwrap()["pulls"], json!([]));
        assert!(at(&|frame| ours(frame) && of("agents")(frame)) < linked);
    }

    // Ann pins the Task and puts it off, for herself: her stream says her
    // row after each, and the owner's says nothing.
    let calls = [
        (
            "agents.pin",
            json!({ "thread": task, "pinned": true }),
            "pinned",
        ),
        (
            "agents.later",
            json!({ "thread": task, "after": "1h" }),
            "later",
        ),
    ];
    for (id, (method, params, field)) in calls.into_iter().enumerate() {
        let call = json!({ "type": "call", "id": 100 + id, "method": method, "project": work,
            "command": banda_kernel::CommandId::new(), "params": params });
        say(&mut ann, call).await;
        let answered = heard_until(&mut ann, |frame| frame["id"] == 100 + id).await;
        let answer = answered.last().unwrap();
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        let hers = |frame: &Value| {
            let rows = frame["data"]["rows"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            rows.iter()
                .any(|row| row["id"] == task && !row[field].is_null())
        };
        let mine = answered.iter().any(hers);
        if !mine {
            heard_until(&mut ann, hers).await;
        }
    }
    // What another Project's Tasks do may come still: no list does.
    let listing = async {
        loop {
            let frame = next(&mut owner).await;
            if !beside(&frame) {
                break frame;
            }
        }
    };
    let quiet = tokio::time::timeout(Duration::from_secs(2), listing).await;
    assert!(
        quiet.is_err(),
        "the owner hears nothing of Ann's marks: {quiet:?}"
    );

    // A turn of the Task says its row to the owner, with no mark of Ann's,
    // and each change of it once.
    let again = json!({ "task": task, "text": "again" }).to_string();
    let sent = engine.banda(&[
        "call",
        "agents.send",
        "--params",
        &again,
        "--project",
        &work,
    ]);
    assert!(sent.get("error").is_none(), "{sent}");
    let done = |frame: &Value| {
        let rows = frame["data"]["rows"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        rows.iter()
            .any(|row| row["id"] == task && row["latest"]["state"] == "done")
    };
    let owners = heard_until(&mut owner, done).await;
    let rows: Vec<Value> = (owners.iter())
        .filter(|frame| is("moved")(frame))
        .flat_map(|frame| {
            frame["data"]["rows"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|row| row["id"] == task)
        .collect();
    assert!(!rows.is_empty(), "{owners:?}");
    for row in &rows {
        assert!(row.get("pinned").is_none_or(Value::is_null), "{row}");
        assert!(row.get("later").is_none_or(Value::is_null), "{row}");
    }
    for pair in rows.windows(2) {
        assert_ne!(pair[0], pair[1], "a row is said again only as it changed");
    }

    // A terminal of the Project that rings the bell calls each Person who
    // may run programs there, as `terminal.calls` would say it, and a
    // viewer, whom it refuses, is told none calls them, and nothing of it.
    let told_none = |frame: &Value| calls_of(frame) == Some(json!({ "terminals": [] }));
    let mut vic = comes_in_as(&engine, "viewer", "Vic").await;
    let opened = called(&mut vic, inbox.clone()).await;
    assert_eq!(opened["ok"]["stream"], 7, "{opened}");
    let first = heard_until(&mut vic, is("whole")).await;
    if !first.iter().any(told_none) {
        heard_until(&mut vic, told_none).await;
    }
    let terminal = "01a25600-0000-7000-8000-000000004967";
    let open = json!({ "terminal": terminal, "program": "sh",
        "args": ["-c", "printf 'done\\a'; sleep 30"], "size": { "cols": 80, "rows": 24 } });
    let opened = engine.banda(&[
        "call",
        "terminal.open",
        "--params",
        &open.to_string(),
        "--project",
        &work,
    ]);
    assert!(opened.get("error").is_none(), "{opened}");
    for session in [&mut owner, &mut ann] {
        let rang = |frame: &Value| {
            calls_of(frame)
                .is_some_and(|calls| calls["terminals"][0]["called"]["words"] == "rang the bell")
        };
        heard_until(session, rang).await;
    }
    let calling = hears_a_terminal_call(&mut vic).await;
    assert!(calling.is_err(), "a viewer hears no terminal: {calling:?}");

    // Ann, made a viewer while her stream is open, has it end: opened
    // again, it tells her none, and nothing of the one that rang.
    let viewer = json!({ "person": her, "role": "viewer" }).to_string();
    engine.banda(&["call", "members.role", "--params", &viewer]);
    heard_until(&mut ann, |frame| {
        frame["type"] == "ended" && frame["stream"] == 7
    })
    .await;
    say(&mut ann, inbox.clone()).await;
    heard_until(&mut ann, |frame| frame["id"] == 7).await;
    let first = heard_until(&mut ann, is("whole")).await;
    if !first.iter().any(told_none) {
        heard_until(&mut ann, told_none).await;
    }
    let calling = hears_a_terminal_call(&mut ann).await;
    assert!(
        calling.is_err(),
        "made a viewer, Ann hears no terminal: {calling:?}"
    );

    // An Agent hears none: its pass keeps it in its Project, and the
    // stream sends one that came through to `tasks`.
    let refused = its_agent(&engine)(&["call", "calls.inbox"]);
    let said = String::from_utf8_lossy(&refused.stdout) + String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains(r#""code":"forbidden""#), "{said}");
}

/// The first terminal list `session` hears in two seconds that a terminal
/// calls in: none, where each it hears says none does.
#[cfg(unix)]
async fn hears_a_terminal_call(session: &mut Socket) -> Result<Value, tokio::time::error::Elapsed> {
    let calling = async {
        loop {
            let frame = next(session).await;
            let terminals = &frame["data"]["list"]["terminals"];
            if frame["data"]["module"] == "terminal" && terminals != &json!([]) {
                break frame;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(2), calling).await
}

/// A gateway account's key is the machine admin's to read, and its own
/// Harness's: an invited member is refused it (#3371).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_gateway_accounts_key_is_read_by_the_admin_not_by_a_member() {
    let dir = signed_in_as(&[]);
    let listed = "[[harness]]\nid = \"claude\"\ncommand = \"true\"\n";
    std::fs::write(dir.path().join("config/harnesses.toml"), listed).unwrap();
    let engine = Engine::start_served_in(dir);
    let added = json!({ "harness": "claude", "id": "or", "name": "OpenRouter",
        "url": "https://openrouter.ai/api", "key": "sk-or-secret" });
    let params = added.to_string();
    engine.banda(&["call", "harnesses.add_gateway", "--params", &params]);
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let asked = json!({ "harness": "or" });

    let ask = json!({ "type": "call", "id": 1, "method": "harnesses.secret",
        "params": asked });
    let refused = called(&mut session, ask).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    let owners = engine.banda(&["call", "harnesses.secret", "--params", &asked.to_string()]);
    assert_eq!(owners["ok"], "sk-or-secret", "{owners}");
}

/// A member is given a byte token for a file inside a Project, and none
/// for one outside it, as Files holds them (#1264, #3112); the owner, who
/// administers the machine, names the machine's own.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_is_given_no_byte_token_for_a_file_outside_the_project() {
    let engine = Engine::start_served();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let folder = std::path::PathBuf::from(made["ok"]["folder"].as_str().unwrap());
    std::fs::write(folder.join("inside.png"), "the Project's").unwrap();
    let outside = folder.parent().unwrap().join("secret.png");
    std::fs::write(&outside, "the machine's").unwrap();
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let ask = |path: &str| json!({ "path": path, "use": "media" });

    for path in [outside.to_str().unwrap(), "../secret.png"] {
        let refused = commanded(&mut session, "bytes.issue", Some(&work), ask(path)).await;
        let said = refused["error"]["message"].as_str().unwrap_or_default();
        assert!(
            said.contains("is outside the Project's folder"),
            "{path}: {refused}"
        );
        let owners = engine.banda(&[
            "call",
            "bytes.issue",
            "--params",
            &ask(path).to_string(),
            "--project",
            &work,
        ]);
        assert!(owners["ok"]["token"].is_string(), "{path}: {owners}");
    }
    let given = commanded(&mut session, "bytes.issue", Some(&work), ask("inside.png")).await;
    assert!(given["ok"]["token"].is_string(), "{given}");
}

/// A member who names a Task's Copy is given a byte token for a file of
/// that Copy, and none for one outside it (#3349); and Files sees it
/// there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_member_is_given_a_byte_token_for_a_file_of_the_copy_it_names() {
    let engine = Engine::start_served();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let folder = std::path::PathBuf::from(made["ok"]["folder"].as_str().unwrap());
    std::fs::write(folder.join("inside.png"), "the Project's").unwrap();
    common::git(&folder, &["init", "-q", "-b", "main"]);
    common::git(&folder, &["add", "-A"]);
    common::git(&folder, &["commit", "-qm", "First"]);
    let params = json!({ "project": work, "name": "a-copy" }).to_string();
    let copied = engine.banda(&["call", "projects.copy", "--params", &params]);
    let copy = std::path::PathBuf::from(copied["ok"]["folder"].as_str().unwrap());
    let drawn = copy.join("drawn.png");
    std::fs::write(&drawn, "the Copy's").unwrap();
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;
    let ask = |path: &str| {
        json!({ "type": "call", "id": 1, "method": "bytes.issue", "project": work,
            "copy": "a-copy", "command": banda_kernel::CommandId::new(),
            "params": { "path": path, "use": "media" } })
    };

    for path in ["drawn.png", drawn.to_str().unwrap()] {
        let given = called(&mut session, ask(path)).await;
        assert!(given["ok"]["token"].is_string(), "{path}: {given}");
    }
    let outside = folder.join("inside.png");
    let refused = called(&mut session, ask(outside.to_str().unwrap())).await;
    assert!(refused["error"].is_object(), "{refused}");

    // Files looks at a file there too, beside the Copy's own folder (#3903).
    let mut look = json!({ "type": "call", "id": 1, "method": "files.stat", "project": work,
        "copy": "a-copy", "params": { "paths": [drawn, ""] } });
    let seen = called(&mut session, look.clone()).await;
    assert_eq!(seen["ok"][0]["kind"], "file", "{seen}");
    assert_eq!(seen["ok"][1]["kind"], "folder", "{seen}");
    look.as_object_mut().unwrap().remove("copy");
    let refused = called(&mut session, look).await;
    assert!(refused["error"].is_object(), "{refused}");
}

/// A Task stands as the lowest role among those who wrote in it (#3374):
/// once a member writes into an admin's Task, in a Project the admin
/// trusts, its Agent administers the machine no more, changes its
/// Person's own no more, and the Task says so once.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_members_message_in_an_admins_task_gives_its_turn_no_admins_right() {
    let engine = start_with_an_agent();
    let admin_only = only_an_admin(&machine_name(&engine));
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let trust = json!({ "project": work, "trusted": true }).to_string();
    engine.banda(&["call", "projects.trust", "--params", &trust]);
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
    assert!(task.is_string(), "{sent}");
    let agent = its_agent(&engine);
    let usage = json!({ "file": "harnesses.toml", "key": "usage.read", "value": "false" });
    let usage = usage.to_string();
    // What its Agent's `banda` answers, under its pass: to a change of
    // the machine's own files, of its Person's Quiet, and of the owner's
    // own settings, as the screen's volume.
    let quiet = json!({ "until": null }).to_string();
    let volume = json!({ "file": "look.toml", "key": "sound.volume", "value": "0.25" });
    let volume = volume.to_string();
    let calls = |method: &str, params: &str| agent(&["call", method, "--params", params]);
    let administers = || calls("keys.settings_set", &usage);
    let quiets = || calls("network.quiet", &quiet);
    let looks = || calls("keys.settings_set", &volume);
    for set in [administers(), quiets(), looks()] {
        assert!(set.status.success(), "the admin's own Task: {set:?}");
    }
    let (_, _, mut session) = a_member_comes_in(&engine, &key()).await;

    // Ann writes into it, twice: what its Agent then asks of the machine's
    // own is asked as her, a member, and the Task says so once.
    for text in ["from Ann", "Ann again"] {
        let hers = json!({ "task": task, "text": text });
        let wrote = commanded(&mut session, "agents.send", Some(&work), hers).await;
        assert!(wrote["error"].is_null(), "{wrote}");
    }
    let set = administers();
    assert!(
        !set.status.success(),
        "her turn's Agent administers: {set:?}"
    );
    assert_eq!(
        refusal(&set.stderr)["error"]["message"],
        admin_only,
        "{set:?}"
    );
    // Nor does it change its Person's own, as their Quiet and their look:
    // the Task is theirs alone no more.
    for set in [quiets(), looks()] {
        assert!(!set.status.success(), "{set:?}");
        let refused = refusal(&set.stderr);
        assert_eq!(refused["error"]["code"], "forbidden", "{set:?}");
        let words = refused["error"]["message"].as_str().unwrap_or_default();
        assert!(words.contains("only they wrote to"), "{set:?}");
    }
    let thread = json!({ "thread": task }).to_string();
    let view = engine.banda(&[
        "call",
        "agents.task",
        "--params",
        &thread,
        "--project",
        &work,
    ]);
    // Once as a line of the Task's; its Agent reads it too, in its next
    // prompt, which the fake agent says back.
    let lines = (view["ok"]["items"].as_array().into_iter().flatten())
        .filter(|item| item["body"]["kind"] == "notice")
        .filter_map(|item| item["body"]["text"].as_str())
        .filter(|text| text.contains("its Agent now works with a member's rights"))
        .count();
    assert_eq!(lines, 1, "{view}");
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
    let shells = engine.dir.path().join("shells.json");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&shells).ok()?).ok();
    let shells = common::wait_for(Duration::from_secs(30), read).expect("a session opened");
    move |args| {
        let mut agent = banda(&engine.dir, args);
        for name in ["BANDA_TOKEN", "BANDA_ENGINE"] {
            agent.env(name, shells["session"][name].as_str().unwrap());
        }
        agent
    }
}

/// The owner's Agent in a Project they do not trust changes their own
/// settings, as the screen's volume, and none of the machine's own, as
/// files.toml's `pinned`, which ask `Administer` of an Agent there
/// (#4198).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_owners_agent_changes_their_own_settings_and_the_machines_only_where_they_trust_it() {
    let engine = start_with_an_agent();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let untrust = json!({ "project": work, "trusted": false }).to_string();
    engine.banda(&["call", "projects.trust", "--params", &untrust]);
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let sent = engine.banda(&[
        "call",
        "agents.send",
        "--params",
        &hello,
        "--project",
        &work,
    ]);
    assert!(sent["ok"]["task"].is_string(), "{sent}");
    let agent = its_agent(&engine);
    let sets = |file: &str, key: &str, value: &str| {
        let set = json!({ "file": file, "key": key, "value": value }).to_string();
        agent(&["call", "keys.settings_set", "--params", &set])
    };
    let own = sets("look.toml", "sound.volume", "0.25");
    assert!(own.status.success(), "the owner's own: {own:?}");
    let machines = sets("files.toml", "pinned", "[]");
    assert!(
        !machines.status.success(),
        "the machine's own: {machines:?}"
    );
    assert_eq!(
        refusal(&machines.stderr)["error"]["message"],
        format!(
            "Only the owner or an admin of {} can do this in a Project its Person trusts.",
            machine_name(&engine)
        ),
        "{machines:?}"
    );
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_task_a_members_device_started_is_theirs_and_its_agent_administers_nothing() {
    let engine = start_with_an_agent();
    let admin_only = only_an_admin(&machine_name(&engine));
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let phone = key();
    let (ann, _, mut session) = a_member_comes_in(&engine, &phone).await;

    // She starts a Task from her phone: it is hers.
    let hello = json!({ "harness": "fake", "text": "hello" });
    let sent = commanded(&mut session, "agents.send", Some(&work), hello).await;
    let task = sent["ok"]["task"].clone();
    assert!(task.is_string(), "{sent}");
    let thread = json!({ "thread": task }).to_string();
    let view = engine.banda(&[
        "call",
        "agents.task",
        "--params",
        &thread,
        "--project",
        &work,
    ]);
    let author = &view["ok"]["items"][0]["author"];
    assert_eq!(*author, json!({ "kind": "person", "id": ann }), "{view}");

    // Its Agent stands as Ann, a member: what needs an admin, as the
    // machine's own files, is refused it.
    let shells = engine.dir.path().join("shells.json");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&shells).ok()?).ok();
    let shells = common::wait_for(Duration::from_secs(30), read).expect("a session opened");
    let usage = json!({ "file": "harnesses.toml", "key": "usage.read", "value": "false" });
    let usage = usage.to_string();
    // What its `banda` answers, under its pass.
    let as_agent = |args: &[&str]| {
        let mut agent = banda(&engine.dir, args);
        for name in ["BANDA_TOKEN", "BANDA_ENGINE"] {
            agent.env(name, shells["session"][name].as_str().unwrap());
        }
        agent.output().unwrap()
    };
    let set = as_agent(&["call", "keys.settings_set", "--params", &usage]);
    assert!(!set.status.success(), "{set:?}");
    assert_eq!(
        refusal(&set.stderr)["error"]["message"],
        admin_only,
        "{set:?}"
    );

    // It sets Ann's Quiet, as she does with the bell, and not the
    // owner's (ADR 0181, decision 5; ADR 0162).
    let quiet = json!({ "until": null }).to_string();
    let set = as_agent(&["call", "network.quiet", "--params", &quiet]);
    assert!(set.status.success(), "{set:?}");
    let set: Value = serde_json::from_slice(&set.stdout).unwrap();
    let hers = commanded(
        &mut session,
        "network.quiet",
        None,
        json!({ "until": null }),
    )
    .await;
    assert_eq!(hers["ok"], set["ok"], "the same Quiet, said once");
    // And reads hers.
    let read = as_agent(&["call", "network.quieted", "--count", "1"]);
    assert!(read.status.success(), "{read:?}");
    let read: Value = serde_json::from_slice(&read.stdout).unwrap();
    assert_eq!(read.get("ok").unwrap_or(&read), &set["ok"], "{read}");
    let owners = engine.banda(&["call", "network.quieted", "--count", "1"]);
    let owners = owners.get("ok").cloned().unwrap_or(owners);
    assert_eq!(owners, json!({ "quiet": null, "here_only": false }));
    // Ann's row is its own, with no word of what it may do: that hangs
    // on its Project's trust too (#2869).
    let listed = as_agent(&["call", "members.list"]);
    let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
    let listed = listed.get("ok").unwrap_or(&listed);
    let own = (listed.as_array().unwrap().iter()).find(|one| one["you"] == true);
    let own = own.unwrap_or_else(|| panic!("{listed}"));
    assert!(own.get("may").is_none(), "{listed}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn another_admin_pairs_their_own_leaves_the_owners_network_be_and_a_person_not_taken_in_comes_again()
 {
    let engine = Engine::start_served();
    let before = engine.banda(&["call", "members.list"])["ok"].clone();
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"admin","name":"Bo"}"#,
    ]);
    let secret = secret_of(&engine, &made);
    let phone = key();
    let device = invited_in(&engine, &secret, &phone, "Bob's phone").await;
    let after = engine.banda(&["call", "members.list"])["ok"].clone();
    let new = |one: &&Value| !before.as_array().unwrap().contains(one);
    let bob = after.as_array().unwrap().iter().find(new).expect("Bob")["person"].clone();
    let (mut session, welcome) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // An admin who is not the owner pairs a device of his by its key: it
    // is his, and not in the owner's network.
    let tablet = json!({ "key": public(&key()), "name": "Bob's tablet", "kind": "browser" });
    let added = commanded(&mut session, "network.add", None, tablet).await;
    assert_eq!(added["ok"]["person"], bob, "{added}");
    let shown = engine.banda(&["call", "network.shown"]);
    assert_eq!(shown["ok"]["devices"], json!([]), "{shown}");
    let listed = engine.banda(&["devices", "list"]);
    let devices = listed["ok"]["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 2, "{listed}");

    // The owner's network itself is not his to change.
    let machine = json!({ "host_key": public(&key()), "name": "Bob's" });
    let refused = commanded(&mut session, "network.admit", None, machine).await;
    let only_the_owner = "Only this machine's owner changes their network: its machines, their \
                          devices and their recovery phrase.";
    assert_eq!(refused["error"]["message"], only_the_owner, "{refused}");
    // His Quiet is his own, and silences nobody else (ADR 0181, decision 5).
    let quiet = json!({ "until": null });
    let his = commanded(&mut session, "network.quiet", None, quiet).await;
    assert!(his["ok"]["quiet"]["at"].is_number(), "{his}");
    let owners = engine.banda(&["call", "network.quieted", "--count", "1"]);
    let owners = owners.get("ok").cloned().unwrap_or(owners);
    assert_eq!(owners, json!({ "quiet": null, "here_only": false }));

    // He invites a Person, and is no admin by the time she comes: she is
    // not taken in, and the owner's own invitation lets her key in after.
    let made = commanded(
        &mut session,
        "network.invite",
        None,
        json!({ "role": "member", "name": "Cy" }),
    )
    .await;
    let his = secret_in(&mut session, &made).await;
    let demoted = json!({ "person": bob, "role": "member" }).to_string();
    engine.banda(&["call", "members.role", "--params", &demoted]);
    let carol = key();
    let holds = |nonce: &str| proof(&his, nonce, &carol);
    let (mut socket, _, asked) = ask_invited(engine.door(), &carol, "Carol's", Some(&holds)).await;
    assert_eq!(asked["type"], "asked", "{asked}");
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    assert_eq!(members.as_array().unwrap().len(), 2, "{members}");
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Ann"}"#,
    ]);
    let secret = secret_of(&engine, &made);
    invited_in(&engine, &secret, &carol, "Carol's").await;
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    assert_eq!(members.as_array().unwrap().len(), 3, "{members}");
}

/// [`a_task`], and Ann come in as a member, with her session.
#[cfg(unix)]
async fn a_task_and_ann(engine: &Engine) -> (String, Value, Socket, impl Fn(&[&str]) -> Value) {
    let (work, task, as_agent) = a_task(engine);
    let (_, _, session) = a_member_comes_in(engine, &key()).await;
    (work, task, session, as_agent)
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

/// #3425: what one Person saw of a Task, their Later and their pin are
/// theirs, and another in it sees none of them; the archive is the
/// Task's, so it leaves everyone's list and wakes everyone's Later.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn each_person_keeps_their_own_read_later_and_pin_and_the_archive_is_the_tasks() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let thread = json!({ "thread": task });
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])
    };

    // The owner reads it, puts it off and pins it: Ann's list shows none.
    owner("agents.read", thread.clone());
    owner("agents.later", json!({ "thread": task, "after": "1h" }));
    owner("agents.pin", json!({ "thread": task, "pinned": true }));
    let mine = listed(&owner("agents.tasks", json!({})), &task);
    assert!(
        mine["seen"].is_string() && mine["pinned"].is_number(),
        "{mine}"
    );
    assert_eq!(mine["stands"]["stand"], "later", "{mine}");
    let theirs = listed(&hers("agents.tasks", json!({})).await, &task);
    for mark in ["later", "pinned", "archived"] {
        assert!(theirs.get(mark).is_none(), "{theirs}");
    }
    // She never wrote in it, so it shows her no mark: no call, and read
    // (slice 2), whatever the owner saw.
    assert_eq!(theirs["rung"], "nothing", "{theirs}");
    // Ann writes to it: that wakes no Later of the owner's.
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let mine = listed(&owner("agents.tasks", json!({})), &task);
    assert!(mine["later"]["woke"].is_null(), "{mine}");
    // While her message is queued, latest still names the previous turn.
    // Wait for her own turn to end before archiving (#3692, #4903).
    let ended = || {
        let latest = &listed(&owner("agents.tasks", json!({})), &task)["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(())
    };
    common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");

    // Ann puts it off too, and the owner archives it: it leaves both
    // lists, every pin goes, and her Later wakes.
    hers("agents.later", json!({ "thread": task, "after": "1h" })).await;
    owner("agents.archive", thread.clone());
    let lists = [
        owner("agents.tasks", json!({})),
        hers("agents.tasks", json!({})).await,
    ];
    for list in lists {
        let listed = listed(&list, &task);
        assert!(
            listed["archived"].is_object() && listed["pinned"].is_null(),
            "{listed}"
        );
        assert!(listed["later"]["woke"].is_object(), "{listed}");
    }
    // Ann brings it back, and the owner's window moves the archive it
    // kept: she took that mark off, so it stays out for both.
    hers("agents.unarchive", thread).await;
    let moved = owner("agents.import_marks", json!({ "archived": [task] }));
    assert_eq!(moved["ok"]["count"], 0, "{moved}");
}

/// #3425: a Person archives a Task for themselves alone: it leaves their
/// list, with their pin and their sleeping Later, and stays in the other's
/// as it was; something new brings it back, and so does their own Bring
/// back, which leaves the Task's archive as it is.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_person_archives_a_task_for_themselves_alone() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])
    };
    let mine = json!({ "thread": task, "mine": true });

    // Both pin it and put it off; the owner archives it for themselves.
    for (method, params) in [
        ("agents.pin", json!({ "thread": task, "pinned": true })),
        ("agents.later", json!({ "thread": task, "after": "1h" })),
    ] {
        owner(method, params.clone());
        hers(method, params).await;
    }
    let archived = owner("agents.archive", mine.clone());
    assert!(archived["error"].is_null(), "{archived}");
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert!(
        theirs["hidden"].is_object() && theirs["archived"].is_null(),
        "{theirs}"
    );
    assert_eq!(theirs["stands"]["stand"], "archived", "{theirs}");
    assert!(
        theirs["pinned"].is_null() && theirs["later"]["woke"].is_object(),
        "{theirs}"
    );
    let hers_now = listed(&hers("agents.tasks", json!({})).await, &task);
    assert!(
        hers_now.get("hidden").is_none() && hers_now.get("archived").is_none(),
        "{hers_now}"
    );
    assert!(
        hers_now["pinned"].is_number() && hers_now["later"]["woke"].is_null(),
        "{hers_now}"
    );
    assert_eq!(hers_now["stands"]["stand"], "later", "{hers_now}");
    // In their own Archive, it is refused their pin, as in everyone's.
    let pin = json!({ "thread": task, "pinned": true }).to_string();
    let pinned = engine.refused(&["call", "agents.pin", "--params", &pin, "--project", &work]);
    assert_eq!(pinned["error"]["code"], "conflict", "{pinned}");
    assert_eq!(theirs["can"]["pin"], false, "{theirs}");

    // Ann writes to it: it is back in the owner's list, their archive
    // gone with it, unread as its turn ends, with no call: she wrote last
    // (#4574).
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let done = || {
        let theirs = listed(&owner("agents.tasks", json!({})), &task);
        // The previous turn can already be quiet while hers is queued (#4903).
        let latest = &theirs["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(theirs)
    };
    let theirs = common::wait_for(Duration::from_secs(30), done).expect("her turn ends");
    assert_eq!(theirs["stands"]["stand"], "turn", "{theirs}");
    assert_eq!(theirs["stands"]["quiet"], true, "{theirs}");
    assert!(theirs.get("hidden").is_none(), "{theirs}");

    // Archived for everyone, then brought back by the owner for themselves
    // alone: the Task's archive stays, and so it stays out for both.
    owner("agents.archive", json!({ "thread": task }));
    owner("agents.unarchive", mine.clone());
    for list in [
        owner("agents.tasks", json!({})),
        hers("agents.tasks", json!({})).await,
    ] {
        let listed = listed(&list, &task);
        assert!(
            listed["archived"].is_object() && listed.get("hidden").is_none(),
            "{listed}"
        );
    }
    // Hidden too, Unarchive for everyone brings it back from both.
    owner("agents.archive", mine);
    owner("agents.unarchive", json!({ "thread": task }));
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert!(
        theirs.get("archived").is_none() && theirs.get("hidden").is_none(),
        "{theirs}"
    );
}

/// #3425: a Task another Person wrote in is closed for everyone: it leaves
/// both lists, says who closed it, takes no message, and nothing new
/// brings it back; only Reopen does, by whoever may write in it. Alone in
/// it, a Person is offered no Close, and a viewer is refused one.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_task_closed_for_everyone_stays_closed_until_reopened() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])
    };
    let refuses = |method: &str, params: Value| {
        let params = params.to_string();
        engine.refused(&["call", method, "--params", &params, "--project", &work])
    };
    let closes = json!({ "thread": task, "close": true });

    // Alone in it, the owner is offered Archive and no Close, and is
    // refused one.
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert_eq!(theirs["can"]["close"], false, "{theirs}");
    assert_eq!(theirs["can"]["archive"], true, "{theirs}");
    let alone = refuses("agents.archive", closes.clone());
    assert_eq!(alone["error"]["code"], "conflict", "{alone}");

    // Ann writes in it: now it closes, for everyone.
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let ended = || {
        let theirs = listed(&owner("agents.tasks", json!({})), &task);
        let latest = &theirs["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(theirs)
    };
    let theirs = common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");
    assert_eq!(theirs["can"]["close"], true, "{theirs}");
    let both = json!({ "thread": task, "close": true, "mine": true });
    let both = refuses("agents.archive", both);
    assert_eq!(both["error"]["code"], "invalid", "{both}");
    let closed = owner("agents.archive", closes.clone());
    assert!(closed["error"].is_null(), "{closed}");
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    let owns = (members.as_array().unwrap().iter()).find(|one| one["owner"] == true);
    let me = owns.expect("the owner")["person"].clone();
    for list in [
        owner("agents.tasks", json!({})),
        hers("agents.tasks", json!({})).await,
    ] {
        let listed = listed(&list, &task);
        assert_eq!(listed["archived"]["by"], me, "{listed}");
        assert_eq!(listed["stands"]["stand"], "archived", "{listed}");
        assert_eq!(listed["can"]["reopen"], true, "{listed}");
        assert_eq!(listed["can"]["close"], false, "{listed}");
    }

    // It takes no message, hers nor the owner's, in words that say it is
    // reopened first; a Later, an Edit and a side chat are refused it too.
    let refused = hers("agents.send", json!({ "task": task, "text": "still?" })).await;
    assert_eq!(
        refused["error"]["message"],
        "This Task is closed for everyone: it takes nothing until it is reopened.",
        "{refused}"
    );
    let later = hers("agents.later", json!({ "thread": task, "after": "1h" })).await;
    assert_eq!(later["error"]["code"], "conflict", "{later}");
    let first = &owner("agents.task", json!({ "thread": task }))["ok"]["turns"][0];
    // Nor are Retry and Edit offered, which it would refuse.
    assert_eq!(first["can"]["rewind"], false, "{first}");
    let first = &first["id"];
    let edit = refuses("agents.may_rewind", json!({ "turn": first }));
    assert_eq!(edit["error"]["code"], "conflict", "{edit}");
    // Nor does its session, by a side chat.
    let side = refuses("agents.side_chat", json!({ "thread": task }));
    assert_eq!(side["error"]["code"], "conflict", "{side}");
    // Closed again, nothing is written; a viewer is refused a Close.
    assert!(owner("agents.archive", closes.clone())["error"].is_null());
    let mut viewer = comes_in_as(&engine, "viewer", "Vic").await;
    let viewed = commanded(&mut viewer, "agents.archive", Some(&work), closes).await;
    assert!(viewed["error"].is_object(), "{viewed}");

    // Ann reopens it: it is back in both lists, and takes her message.
    let reopened = hers("agents.unarchive", json!({ "thread": task })).await;
    assert!(reopened["error"].is_null(), "{reopened}");
    let theirs = listed(&owner("agents.tasks", json!({})), &task);
    assert!(theirs.get("archived").is_none(), "{theirs}");
    let first = &owner("agents.task", json!({ "thread": task }))["ok"]["turns"][0];
    assert_eq!(first["can"]["rewind"], true, "{first}");
    let wrote = hers("agents.send", json!({ "task": task, "text": "again" })).await;
    assert!(wrote["error"].is_null(), "{wrote}");
}

/// #5369: a member is removed and let in again as themselves, with the
/// Project open all along: what they had waiting there ended with the
/// removal, and what they write since goes on.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn what_a_member_had_waiting_stays_over_as_they_come_in_again() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    common::fake_harness(&config, &dir.path().join("shells.json"), None);
    let path = fake_tailscale(&dir);
    let engine = Engine::start_with(dir, &[("PATH", &path), ("BANDA_TEST_NETWORK", "1")]);
    let ann = json!(banda_kernel::PersonId::new());
    let mut hers = Hers::set_up(&ann).await;
    let (work, _, _) = a_task(&engine);
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        engine.banda(&["call", method, "--params", &params, "--project", &work])["ok"].clone()
    };
    let mut comes_in = async || {
        let role = r#"{"role":"member","name":"Ann"}"#;
        let made = engine.banda(&["call", "network.invite", "--params", role]);
        let secret = secret_of(&engine, &made);
        let paired = hers.comes_in(&engine, &secret).await;
        assert_eq!(paired["type"], "paired", "{paired}");
        let device = &paired["device"];
        let (session, welcome) =
            come_in_from(engine.door(), device, &hers.laptop, Some(BROWSER)).await;
        assert_eq!(welcome["type"], "welcome", "{welcome}");
        session
    };
    // Where the turn of `sent` stands once it is `state`.
    let becomes = |sent: &Value, state: &str| {
        let stands = || {
            let task = owner("agents.task", json!({ "thread": sent["task"] }));
            let turns = task["turns"].as_array().unwrap().clone();
            let turn = turns.into_iter().find(|turn| turn["id"] == sent["turn"]);
            (turn?["state"] == state).then_some(())
        };
        common::wait_for(Duration::from_secs(30), stands)
            .unwrap_or_else(|| panic!("{sent} is not {state}"));
    };

    let mut session = comes_in().await;
    let works = owner(
        "agents.send",
        json!({ "harness": "fake", "text": "wait here" }),
    );
    becomes(&works, "running");
    let says = |text: &str| json!({ "task": works["task"], "text": text });
    let before = commanded(&mut session, "agents.send", Some(&work), says("before")).await;
    becomes(&before["ok"], "queued");
    owner("agents.stop", json!({ "turn": works["turn"] }));
    becomes(&works, "stopped");

    let removed = json!({ "person": ann }).to_string();
    engine.banda(&["call", "members.remove", "--params", &removed]);
    let mut session = comes_in().await;
    let since = commanded(&mut session, "agents.send", Some(&work), says("since")).await;
    owner("agents.resume", json!({ "thread": works["task"] }));
    becomes(&since["ok"], "done");
    becomes(&before["ok"], "stopped");
}

/// Undo names a particular Close. Two windows may close a Task at
/// once, or reopen it and close it again before the toast goes (#5081).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn undo_takes_back_only_the_close_that_wrote_the_mark() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let owner = |method: &str, params: Value| {
        engine.banda(&[
            "call",
            method,
            "--params",
            &params.to_string(),
            "--project",
            &work,
        ])
    };
    let row = || listed(&owner("agents.tasks", json!({})), &task);
    // Alone in the Task, the owner can undo an ordinary Archive.
    // The next one is still on their screen when Ann starts writing.
    let plain = json!({ "thread": task, "only_plain": true });
    assert_eq!(row()["can"]["close"], false);
    owner("agents.archive", json!({ "thread": task }));
    owner("agents.unarchive", plain.clone());
    assert!(row().get("archived").is_none());
    let missing = commanded(&mut ann, "agents.unarchive", Some(&work), plain.clone()).await;
    assert_eq!(missing["error"]["code"], "conflict", "{missing}");
    owner("agents.archive", json!({ "thread": task }));
    let wrote = commanded(
        &mut ann,
        "agents.send",
        Some(&work),
        json!({ "task": task, "text": "also here" }),
    )
    .await;
    assert!(wrote["error"].is_null(), "{wrote}");
    // Close may already be offered while Ann's message is queued (#4903).
    let now = common::wait_for(Duration::from_secs(30), || {
        let now = row();
        let latest = &now["latest"];
        (latest["turn"] == wrote["ok"]["turn"] && latest["state"] == "done").then_some(now)
    })
    .expect("her turn ends");
    assert_eq!(now["can"]["close"], true, "{now}");

    let close = |command: banda_kernel::CommandId| {
        json!({
            "type": "call", "id": 1, "project": work, "method": "agents.archive",
            "params": { "thread": task, "close": true }, "command": command,
        })
    };
    let first = banda_kernel::CommandId::new();
    let second = banda_kernel::CommandId::new();
    for command in [first, second] {
        let reply = called(&mut ann, close(command)).await;
        assert!(reply["error"].is_null(), "{reply}");
    }
    let undo = |command: banda_kernel::CommandId| json!({ "thread": task, "undo_close": command });
    for (method, params) in [
        ("agents.archive", undo(first)),
        ("agents.archive", plain.clone()),
        (
            "agents.unarchive",
            json!({ "thread": task, "mine": true, "only_plain": true }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "close": true, "only_plain": true }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "undo_close": first, "only_plain": true }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "mine": true, "undo_close": first }),
        ),
        (
            "agents.unarchive",
            json!({ "thread": task, "close": true, "undo_close": first }),
        ),
    ] {
        let reply = commanded(&mut ann, method, Some(&work), params).await;
        assert_eq!(reply["error"]["code"], "invalid", "{reply}");
    }
    // The owner's Undo of that ordinary Archive cannot reopen Ann's Close.
    let stale = engine.refused(&[
        "call",
        "agents.unarchive",
        "--params",
        &plain.to_string(),
        "--project",
        &work,
    ]);
    assert_eq!(stale["error"]["code"], "conflict", "{stale}");
    assert_eq!(row()["archived"]["close_id"], json!(first));

    // The second command wrote nothing. Its Undo leaves the first in place.
    let refused = commanded(&mut ann, "agents.unarchive", Some(&work), undo(second)).await;
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
    assert_eq!(row()["archived"]["close_id"], json!(first));

    // The owner reopens it and closes it again while Ann can still click Undo.
    owner("agents.unarchive", json!({ "thread": task }));
    let mine = json!({ "thread": task, "mine": true });
    let hid = commanded(&mut ann, "agents.archive", Some(&work), mine).await;
    assert!(hid["error"].is_null(), "{hid}");
    owner("agents.archive", json!({ "thread": task, "close": true }));
    let latest = row()["archived"]["close_id"].clone();
    assert!(latest.is_string() && latest != json!(first));
    // A caller copying an absent close_id must never turn a conditional
    // Undo into an unconditional Reopen by sending null.
    let missing = json!({ "thread": task, "undo_close": null });
    let bad = commanded(&mut ann, "agents.unarchive", Some(&work), missing).await;
    assert_eq!(bad["error"]["code"], "invalid", "{bad}");
    let refused = commanded(&mut ann, "agents.unarchive", Some(&work), undo(first)).await;
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
    assert_eq!(row()["archived"]["close_id"], latest);
    let hers = commanded(&mut ann, "agents.tasks", Some(&work), json!({})).await;
    assert!(listed(&hers, &task)["hidden"].is_object(), "{hers}");

    let back = owner(
        "agents.unarchive",
        json!({ "thread": task, "undo_close": latest }),
    );
    assert!(back["error"].is_null(), "{back}");
    assert!(row().get("archived").is_none());
}

/// #3425: an Agent's Later is kept as the Person its Task acts for keeps
/// theirs, and whoever writes to it wakes it, as before.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_message_from_another_member_wakes_the_later_its_agent_set() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, as_agent) = a_task_and_ann(&engine).await;
    as_agent(&["call", "agents.later", "--params", r#"{"after":"1h"}"#]);
    let hers = json!({ "task": task, "text": "and you" });
    let wrote = commanded(&mut ann, "agents.send", Some(&work), hers).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let list = engine.banda(&["call", "agents.tasks", "--project", &work]);
    let mine = listed(&list, &task);
    assert_eq!(mine["later"]["woke"]["by"], "message", "{mine}");
}

/// #3425: `agents.tasks` says whose marks it read: the calling Person's,
/// and an Agent's own Person's while no member but them wrote in its Task,
/// no one's after. So an Agent never reads what another put off, pinned
/// or has not looked at, and still which Tasks work, ask or wait.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_agents_list_shows_its_own_persons_marks_and_no_one_elses() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, as_agent) = a_task_and_ann(&engine).await;
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    let person = |member: bool| {
        let mut members = members.as_array().unwrap().iter();
        let found = members.find(|one| (one["role"] == "member") == member);
        found.expect("the owner and Ann")["person"].clone()
    };
    let (me, her) = (person(false), person(true));
    let owner = |method: &str, params: Value| {
        let params = params.to_string();
        let answer = engine.banda(&["call", method, "--project", &work, "--params", &params]);
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer
    };
    let mut hers =
        async |method: &str, params: Value| commanded(&mut ann, method, Some(&work), params).await;
    let ended = |task: &Value, turn: &Value| {
        let done = || {
            let latest = listed(&owner("agents.tasks", json!({})), task)["latest"].clone();
            (latest["turn"] == *turn && latest["state"] == "done").then_some(())
        };
        common::wait_for(Duration::from_secs(30), done).expect("the turn ends");
    };

    // Ann begins a Task of her own, and marks it and the owner's; the
    // owner marks theirs.
    let sent = hers("agents.send", json!({ "harness": "fake", "text": "hello" })).await;
    let hers_task = sent["ok"]["task"].clone();
    ended(&hers_task, &sent["ok"]["turn"]);
    for one in [&hers_task, &task] {
        hers("agents.pin", json!({ "thread": one, "pinned": true })).await;
        hers("agents.later", json!({ "thread": one, "after": "1h" })).await;
    }
    owner("agents.read", json!({ "thread": task }));
    owner("agents.pin", json!({ "thread": task, "pinned": true }));

    let list = owner("agents.tasks", json!({}));
    assert_eq!(list["ok"]["reader"], me, "{list}");
    let list = hers("agents.tasks", json!({})).await;
    assert_eq!(list["ok"]["reader"], her, "{list}");
    let put_off = listed(&list, &hers_task);
    assert_eq!(put_off["stands"]["stand"], "later", "{put_off}");

    // The owner's Agent: the owner's marks, as their window reads them.
    let marks = ["later", "seen", "pinned", "hidden", "rung", "stands"];
    let its = as_agent(&["call", "agents.tasks"]);
    assert_eq!(its["ok"]["reader"], me, "{its}");
    let mine = owner("agents.tasks", json!({}));
    for one in [&task, &hers_task] {
        let (its, mine) = (listed(&its, one), listed(&mine, one));
        for mark in marks {
            assert_eq!(its.get(mark), mine.get(mark), "{mark} of {its}");
        }
    }
    let its_own = listed(&its, &task);
    assert!(its_own["pinned"].is_number() && its_own["seen"].is_string());
    let of_hers = listed(&its, &hers_task);
    assert_eq!(of_hers["stands"]["stand"], "open", "{of_hers}");
    assert!(of_hers.get("later").is_none() && of_hers.get("pinned").is_none());
    let one = json!({ "task": hers_task }).to_string();
    let alone = as_agent(&["call", "agents.tasks", "--params", &one]);
    assert_eq!(listed(&alone, &hers_task), of_hers, "read alone");
    let short = as_agent(&["call", "agents.tasks", "--params", r#"{"short":true}"#]);
    let cards = short["ok"]["cards"].as_array().unwrap();
    let card = |task: &Value| cards.iter().find(|card| card["task"] == *task).unwrap();
    assert!(card(&task)["pinned"].is_number(), "{short}");
    assert!(card(&hers_task).get("pinned").is_none(), "{short}");

    // Ann writes in its Task: its Agent reads for no one, and still that
    // each Task is there and how its work stands.
    let wrote = hers("agents.send", json!({ "task": task, "text": "and you" })).await;
    ended(&task, &wrote["ok"]["turn"]);
    let its = as_agent(&["call", "agents.tasks"]);
    assert!(its["ok"]["reader"].is_null(), "{its}");
    for one in [&task, &hers_task] {
        let row = listed(&its, one);
        for mark in ["later", "seen", "pinned", "hidden"] {
            assert!(row.get(mark).is_none(), "{mark} of {row}");
        }
        assert_eq!(row["rung"], "nothing", "it calls no one: {row}");
        assert_eq!(row["stands"]["stand"], "open", "{row}");
        assert_eq!(row["latest"]["state"], "done", "{row}");
    }
    // Nor does any Task wait for it, though its turn ended waits for Ann.
    let waits = json!({ "waits": true });
    let its = as_agent(&["call", "agents.tasks", "--params", &waits.to_string()]);
    assert_eq!(its["ok"]["tasks"], json!([]), "{its}");
    let for_her = hers("agents.tasks", waits).await;
    let hers_waits = listed(&for_her, &task);
    assert_eq!(hers_waits["stands"]["calls"], "done", "{for_her}");
}

/// #3425: on a machine of one Person, an Agent that leads others reads
/// their list as they do, in every field but what only a Person may do,
/// also once another Project's Agent wrote in its Task, whose Person the
/// kernel does not know there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_leading_agent_reads_its_persons_list_though_another_projects_agent_wrote_to_it() {
    let engine = start_with_an_agent();
    let (work, task, lead) = a_task(&engine);
    let in_work = |args: &[&str]| engine.banda(&[args, &["--project", &work]].concat());
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let led = lead(&["call", "agents.send", "--params", &hello])["ok"]["task"].clone();
    let one = json!({ "thread": led, "pinned": true }).to_string();
    in_work(&["call", "agents.pin", "--params", &one]);

    // Once all rests, both read the same rows, field by field.
    let as_theirs = || {
        let mut theirs = in_work(&["call", "agents.tasks"])["ok"].clone();
        let its = lead(&["call", "agents.tasks"])["ok"].clone();
        for row in theirs["tasks"].as_array_mut().unwrap() {
            let row = row.as_object_mut().unwrap();
            row.remove("can");
            row.remove("manages");
        }
        let rows = theirs["tasks"].as_array().unwrap();
        let rest = rows.iter().all(|row| row["latest"]["state"] == "done");
        let same = its["tasks"] == theirs["tasks"] && its["reader"] == theirs["reader"];
        (rest && same).then_some(its)
    };
    let before = common::wait_for(Duration::from_secs(30), as_theirs).expect("the same list");
    let row = |list: &Value| listed(&json!({ "ok": list }), &led);
    assert_eq!(row(&before)["stands"]["calls"], "done", "{before}");
    assert!(row(&before)["pinned"].is_number(), "{before}");

    std::fs::remove_file(engine.dir.path().join("shells.json")).unwrap();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Home"}"#]);
    let home = made["ok"]["id"].as_str().unwrap().to_owned();
    engine.banda(&[
        "call",
        "agents.send",
        "--project",
        &home,
        "--params",
        &hello,
    ]);
    let other = its_agent(&engine);
    let asks = json!({ "project": work, "task": task, "text": "from Home" }).to_string();
    let wrote = other(&["call", "agents.send", "--params", &asks]);
    assert!(wrote.status.success(), "{wrote:?}");
    let heard = || {
        let one = json!({ "thread": task }).to_string();
        let view = in_work(&["call", "agents.task", "--params", &one]);
        view.to_string().contains("from Home").then_some(())
    };
    common::wait_for(Duration::from_secs(30), heard).expect("it was written to");
    let after = common::wait_for(Duration::from_secs(30), as_theirs).expect("the same list still");
    assert_eq!(row(&after), row(&before));

    // In a Project the Person does not trust, the kernel cannot say the
    // Agent stands as an admin there: it reads for no one, and shows no
    // one's marks, never another's. Its session ends with the trust, so it
    // reads by the pass of the turn after.
    let untrust = json!({ "project": work, "trusted": false }).to_string();
    engine.banda(&["call", "projects.trust", "--params", &untrust]);
    std::fs::remove_file(engine.dir.path().join("shells.json")).unwrap();
    let again = json!({ "task": task, "text": "and again" }).to_string();
    in_work(&["call", "agents.send", "--params", &again]);
    let lead = its_agent(&engine);
    let its = lead(&["call", "agents.tasks"]);
    assert!(its.status.success(), "{its:?}");
    let its: Value = serde_json::from_slice(&its.stdout).unwrap();
    assert!(its["ok"]["reader"].is_null(), "{its}");
    for row in its["ok"]["tasks"].as_array().unwrap() {
        for mark in ["later", "seen", "pinned", "hidden"] {
            assert!(row.get(mark).is_none(), "{mark} of {row}");
        }
    }
}

/// #3425, slice 2: a Task calls the one who wrote in it last. Ann writes
/// after the owner and its turn ends: it calls her; the owner, who wrote
/// before, sees it unread with no call, Done's mark in their list and
/// nothing in their counts (#4574); Carol, who never wrote, no call and
/// no mark.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_task_calls_the_one_who_wrote_last_and_the_others_see_it_unread() {
    let engine = start_with_an_agent();
    let (work, task, mut ann, _) = a_task_and_ann(&engine).await;
    let mine = || {
        listed(
            &engine.banda(&["call", "agents.tasks", "--project", &work]),
            &task,
        )
    };
    let first = mine()["latest"]["turn"].clone();
    let hers = json!({ "task": task, "text": "and you" });
    let wrote = commanded(&mut ann, "agents.send", Some(&work), hers).await;
    assert!(wrote["error"].is_null(), "{wrote}");
    let ended = || {
        let latest = mine()["latest"].clone();
        (latest["turn"] != first && latest["state"] == "done").then_some(())
    };
    common::wait_for(Duration::from_secs(30), ended).expect("her turn ends");
    let theirs = listed(
        &commanded(&mut ann, "agents.tasks", Some(&work), json!({})).await,
        &task,
    );
    assert_eq!(theirs["stands"]["calls"], "done", "{theirs}");
    assert!(theirs.get("rung").is_none(), "{theirs}");
    let mine = mine();
    assert_eq!(mine["stands"]["stand"], "turn", "{mine}");
    assert_eq!(mine["stands"]["calls"], "done", "{mine}");
    assert_eq!(mine["stands"]["quiet"], true, "{mine}");
    assert!(mine["seen"].is_null() && mine["rung"] == "unread", "{mine}");
    let counted = engine.banda(&["status"])["agents"]["threads"].clone();
    let calls = |row: &Value| row["thread"] == task;
    assert!(!counted.as_array().unwrap().iter().any(calls), "{counted}");
    // Carol comes in, and never wrote in it.
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Carol"}"#,
    ]);
    let carol = key();
    let device = invited_in(&engine, &secret_of(&engine, &made), &carol, "Carol's").await;
    let (mut carol, welcome) = come_in_from(engine.door(), &device, &carol, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let hers = commanded(&mut carol, "agents.tasks", Some(&work), json!({})).await;
    let hers = listed(&hers, &task);
    assert_eq!(hers["stands"]["stand"], "open", "{hers}");
    assert_eq!(hers["rung"], "nothing", "{hers}");
    // No mark either: its latest turn reads as seen, so it is not unread.
    assert_eq!(hers["seen"], hers["latest"]["turn"], "{hers}");
}

/// Where a push reaches a device, as its browser's subscription has it:
/// nowhere, so the engine says in its log that none went.
#[cfg(unix)]
fn pushes_nowhere() -> Value {
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
    let made = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
        .unwrap();
    // PKCS#8 of a P-256 key, as ring writes it: the private half at 36,
    // the public one last.
    let made = made.as_ref();
    let (signs, key) = (&made[36..68], &made[made.len() - 65..]);
    json!({ "subscription": {
        "endpoint": "https://127.0.0.1:1/push",
        "p256dh": URL_SAFE_NO_PAD.encode(key),
        "auth": URL_SAFE_NO_PAD.encode([7u8; 16]),
        "key": URL_SAFE_NO_PAD.encode(key),
        "signs": URL_SAFE_NO_PAD.encode(signs),
    } })
}

/// The owner's phone comes in and takes pushes, which go nowhere.
#[cfg(unix)]
async fn a_phone_takes_pushes(engine: &Engine) -> Socket {
    let key = key();
    let made = engine.banda(&["call", "network.invite", "--params", "{}"]);
    let phone = invited_in(engine, &secret_of(engine, &made), &key, "The phone").await;
    let (mut owner, _) = come_in_from(engine.door(), &phone, &key, Some(BROWSER)).await;
    let said = commanded(&mut owner, "network.push_to", None, pushes_nowhere()).await;
    assert!(said["error"].is_null(), "{said}");
    owner
}

/// What the engine wrote in its log.
fn logged(engine: &Engine) -> String {
    std::fs::read_to_string(engine.dir.path().join("state/logs/engine.log")).unwrap_or_default()
}

/// How many calls the engine tried to push in vain, to `device` or to any.
#[cfg(unix)]
fn not_pushed(engine: &Engine, device: Option<&Value>) -> usize {
    let device = device.map_or("", |device| device.as_str().unwrap());
    (logged(engine).lines())
        .filter(|line| line.contains("a call was not pushed") && line.contains(device))
        .count()
}

/// A call in a Project made a moment ago is told at once, as in any other:
/// the engine hears that the Project came, and reads them by no clock
/// (#3733). By one of 2 s, five of them came 9 s late in all.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_call_in_a_project_made_just_now_is_told_at_once() {
    let engine = start_with_an_agent();
    let mut owner = a_phone_takes_pushes(&engine).await;
    let tried = || not_pushed(&engine, None);
    let mut made_already = 0;
    // Makes a Project, whose one Task is done: how long after that it is
    // told of, if it is.
    let mut told = async || {
        let before = tried();
        made_already += 1;
        let name = json!({ "name": format!("New {made_already}") });
        let made = commanded(&mut owner, "projects.create", None, name).await;
        assert!(made["error"].is_null(), "{made}");
        let project = made["ok"]["id"].as_str().unwrap().to_owned();
        let hello = json!({ "harness": "fake", "text": "hello" });
        let sent = commanded(&mut owner, "agents.send", Some(&project), hello).await;
        assert!(sent["error"].is_null(), "{sent}");
        let list = json!({
            "type": "call", "id": 1, "method": "agents.tasks", "project": project, "params": {},
        });
        for _ in 0..1000 {
            let listed = called(&mut owner, list.clone()).await;
            if listed["ok"]["tasks"][0]["stands"]["calls"] == "done" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let done = std::time::Instant::now();
        common::wait_for(Duration::from_secs(10), || (tried() > before).then_some(()))
            .map(|()| done.elapsed())
    };
    // The Tasks are read once before one is news: on a slow machine the
    // first Project may come before that.
    let mut first = None;
    for _ in 0..4 {
        first = told().await;
        if first.is_some() {
            break;
        }
    }
    first.unwrap_or_else(|| panic!("the phone was not pushed to: {:?}", logged(&engine)));
    let mut late = Vec::new();
    for _ in 0..5 {
        late.push(told().await.expect("a call in a new Project is told"));
    }
    let all: Duration = late.iter().sum();
    assert!(all < Duration::from_millis(2500), "told late: {late:?}");
}

/// A Task that is done and unseen, put in the archive and taken out, calls
/// as it did, and is pushed no more (#3715). What is done next is.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_task_out_of_the_archive_is_not_pushed_again() {
    let engine = start_with_an_agent();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let mut owner = a_phone_takes_pushes(&engine).await;
    let tried = || not_pushed(&engine, None);
    let mut told = async |task: Option<&Value>| {
        let before = tried();
        let hello = json!({ "harness": "fake", "text": "hello", "task": task });
        let sent = commanded(&mut owner, "agents.send", Some(&work), hello).await;
        assert!(sent["error"].is_null(), "{sent}");
        let pushed = common::wait_for(Duration::from_secs(10), || (tried() > before).then_some(()));
        pushed.map(|()| sent["ok"]["task"].clone())
    };
    // The Tasks are read once before one is news.
    let mut task = None;
    for _ in 0..4 {
        task = told(None).await;
        if task.is_some() {
            break;
        }
    }
    let task = task.unwrap_or_else(|| panic!("the phone was not pushed to: {:?}", logged(&engine)));
    // Longer than a call may come late to a reading (`LATE` in the
    // notifications' tell.rs): its own time says that it is old.
    tokio::time::sleep(Duration::from_secs(6)).await;
    let before = tried();
    for mark in ["agents.archive", "agents.unarchive"] {
        let one = json!({ "task": task });
        let said = engine.banda(&[
            "call",
            mark,
            "--project",
            &work,
            "--params",
            &one.to_string(),
        ]);
        assert!(said["error"].is_null(), "{said}");
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(tried(), before, "pushed again: {:?}", logged(&engine));
    told(Some(&task))
        .await
        .expect("what is done next is pushed");
}

/// ADR 0196, decision 7, on a machine of two Persons: each one's devices
/// are pushed what calls that one, and held by where that one looks and by
/// their Quiet, and by nobody else's.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_call_is_pushed_to_its_own_persons_devices_and_held_by_them_alone() {
    let engine = start_with_an_agent();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let (hers, mine) = (key(), key());
    let (_, her_phone, mut ann) = a_member_comes_in(&engine, &hers).await;
    let made = engine.banda(&["call", "network.invite", "--params", "{}"]);
    let my_phone = invited_in(&engine, &secret_of(&engine, &made), &mine, "The phone").await;
    let (mut owner, welcome) = come_in_from(engine.door(), &my_phone, &mine, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    for session in [&mut ann, &mut owner] {
        let said = commanded(session, "network.push_to", None, pushes_nowhere()).await;
        assert!(said["error"].is_null(), "{said}");
    }
    let pushes = async |session: &mut Socket| {
        let said = commanded(session, "notifications.pushes", None, json!({})).await;
        assert!(said["error"].is_null(), "{said}");
        said["ok"].clone()
    };
    assert_eq!(pushes(&mut ann).await, json!({ "devices": [her_phone] }));
    assert_eq!(pushes(&mut owner).await, json!({ "devices": [my_phone] }));

    // The owner looks at Banda on their phone: that holds theirs, and
    // Ann's go as ever.
    let (mut window, _) = come_in_from(engine.door(), &my_phone, &mine, Some(BROWSER)).await;
    let front = json!({ "type": "stream", "id": 1, "method": "network.front", "params": {} });
    say(&mut window, front).await;
    let held = async |session: &mut Socket, why: Value| {
        for _ in 0..100 {
            if pushes(session).await["held"] == why {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("not held by {why}: {}", pushes(session).await);
    };
    held(&mut owner, json!("looking")).await;
    held(&mut ann, Value::Null).await;
    // Nor is Ann told that she looks at Banda elsewhere: only they do.
    let (mut window_of_hers, _) =
        come_in_from(engine.door(), &her_phone, &hers, Some(BROWSER)).await;
    let elsewhere =
        json!({ "type": "stream", "id": 1, "method": "network.elsewhere", "params": {} });
    called(&mut window_of_hers, elsewhere).await;
    let said = next(&mut window_of_hers).await;
    assert_eq!(said["data"], json!(false), "{said}");

    // A Task of Ann's is done: her phone is pushed to, though the owner
    // looks, and the owner's is not.
    let tried = |device: &Value| not_pushed(&engine, Some(device));
    // Her Tasks are read once before one is news, so on a slow machine it
    // may be a later one.
    let mut pushed = None;
    for _ in 0..4 {
        let hello = json!({ "harness": "fake", "text": "hello" });
        let sent = commanded(&mut ann, "agents.send", Some(&work), hello).await;
        assert!(sent["error"].is_null(), "{sent}");
        pushed = common::wait_for(Duration::from_secs(10), || {
            (tried(&her_phone) > 0).then_some(())
        });
        if pushed.is_some() {
            break;
        }
    }
    pushed.unwrap_or_else(|| panic!("her phone was not pushed to: {:?}", logged(&engine)));
    assert_eq!(tried(&my_phone), 0, "{:?}", logged(&engine));

    // The owner's window goes, and Ann looks at hers: a Task of the
    // owner's is pushed to theirs alone.
    drop(window);
    let front = json!({ "type": "stream", "id": 2, "method": "network.front", "params": {} });
    say(&mut window_of_hers, front).await;
    held(&mut ann, json!("looking")).await;
    held(&mut owner, Value::Null).await;
    let hers_before = tried(&her_phone);
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let sent = [
        "call",
        "agents.send",
        "--params",
        &hello,
        "--project",
        &work,
    ];
    engine.banda(&sent);
    let pushed = common::wait_for(Duration::from_secs(30), || {
        (tried(&my_phone) > 0).then_some(())
    });
    pushed.unwrap_or_else(|| panic!("the owner's phone was not pushed to: {:?}", logged(&engine)));
    assert_eq!(tried(&her_phone), hers_before, "{:?}", logged(&engine));

    // Ann's own Quiet holds hers, and not the owner's.
    drop(window_of_hers);
    held(&mut ann, Value::Null).await;
    let quiet = commanded(&mut ann, "network.quiet", None, json!({})).await;
    assert!(quiet["error"].is_null(), "{quiet}");
    held(&mut ann, json!("quiet")).await;
    held(&mut owner, Value::Null).await;
}

/// The window of a device hears what it is to tell its Person of (ADR
/// 0196, decisions 2, 5 and 6): each while they look at none, the ones
/// they look at otherwise, and none in Quiet; never another Person's. Each
/// word is the window's next, so one it was not to hear would come first.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_window_hears_the_calls_its_device_is_to_tell_of() {
    let engine = start_with_an_agent();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let (hers, mac_key, phone_key) = (key(), key(), key());
    let (_, her_phone, _ann) = a_member_comes_in(&engine, &hers).await;
    let mut mine = Vec::new();
    for (key, name) in [(&mac_key, "The Mac"), (&phone_key, "The phone")] {
        let made = engine.banda(&["call", "network.invite", "--params", "{}"]);
        mine.push(invited_in(&engine, &secret_of(&engine, &made), key, name).await);
    }
    // A window of `device`'s that hears `method`, past its first piece.
    let hears = async |device: &Value, key: &Ed25519KeyPair, method: &str| {
        let (mut window, _) = come_in_from(engine.door(), device, key, Some(BROWSER)).await;
        let stream = json!({ "type": "stream", "id": 1, "method": method, "params": {} });
        let mut said = called(&mut window, stream).await;
        while said["type"] != "piece" {
            assert!(said["error"].is_null(), "{said}");
            said = next(&mut window).await;
        }
        (window, said["data"].clone())
    };
    let (mut on_mac, first) = hears(&mine[0], &mac_key, "notifications.tells").await;
    assert_eq!(first, json!({ "calling": [] }), "this machine decides");
    let (mut on_phone, _) = hears(&mine[1], &phone_key, "notifications.tells").await;
    let (mut on_hers, _) = hears(&her_phone, &hers, "notifications.tells").await;

    let runs = || {
        let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
        let sent = engine.banda(&[
            "call",
            "agents.send",
            "--params",
            &hello,
            "--project",
            &work,
        ]);
        sent["ok"]["task"].clone()
    };
    // The word `window` hears next.
    let word = async |window: &mut Socket| {
        let said = tokio::time::timeout(Duration::from_secs(20), next(window)).await;
        said.map(|said| said["data"].clone())
    };
    // What calls is named as the Task's own list names it.
    let call = |task: &Value| {
        let tasks = engine.banda(&["call", "agents.tasks", "--project", &work]);
        let by = listed(&tasks, task)["stands"]["by"].clone();
        assert!(by.is_string(), "{tasks}");
        json!({ "task": task, "chime": "done", "by": by })
    };
    let done = |task: &Value| json!({ "tell": [call(task)] });
    let held = async |why: &str| {
        let held = common::wait_for(Duration::from_secs(10), || {
            let said = engine.banda(&["call", "notifications.pushes", "--params", "{}"]);
            (said["ok"]["held"].as_str().unwrap_or("none") == why).then_some(())
        });
        held.unwrap_or_else(|| panic!("not held by {why}"));
    };

    // The owner looks at neither: both tell them.
    let first = runs();
    assert_eq!(word(&mut on_mac).await.unwrap(), done(&first));
    assert_eq!(word(&mut on_phone).await.unwrap(), done(&first));
    // A window that comes now hears that it calls, as no news.
    let (_, calling) = hears(&mine[0], &mac_key, "notifications.tells").await;
    assert_eq!(calling, json!({ "calling": [call(&first)] }));

    // They look at the Mac: it alone tells them.
    let (mac_in_front, _) = hears(&mine[0], &mac_key, "network.front").await;
    let on_the_mac = runs();
    assert_eq!(word(&mut on_mac).await.unwrap(), done(&on_the_mac));
    // At both: both do, and the phone was not told of the one before.
    let (phone_in_front, _) = hears(&mine[1], &phone_key, "network.front").await;
    let on_both = runs();
    assert_eq!(word(&mut on_mac).await.unwrap(), done(&on_both));
    assert_eq!(word(&mut on_phone).await.unwrap(), done(&on_both));

    // In Quiet neither does, nor as it ends.
    drop((mac_in_front, phone_in_front));
    held("none").await;
    engine.banda(&["call", "network.quiet", "--params", "{}"]);
    held("quiet").await;
    let in_quiet = runs();
    let ends = common::wait_for(Duration::from_secs(20), || {
        let tasks = engine.banda(&["call", "agents.tasks", "--project", &work]);
        (listed(&tasks, &in_quiet)["stands"]["calls"] == "done").then_some(())
    });
    ends.expect("the Task is done in Quiet");
    // Its news is read within the moment facts gather.
    tokio::time::sleep(Duration::from_secs(1)).await;
    engine.banda(&["call", "network.quiet", "--params", r#"{"until":0}"#]);
    held("none").await;
    let after = runs();
    assert_eq!(word(&mut on_mac).await.unwrap(), done(&after));
    assert_eq!(word(&mut on_phone).await.unwrap(), done(&after));

    // None of it was another Person's to hear.
    let hers = tokio::time::timeout(Duration::from_millis(500), next(&mut on_hers)).await;
    assert!(hers.is_err(), "{hers:?}");
}

/// `banda`, a program its Person runs, opens a Pane where they are: in
/// the arrangement of their window touched last, at a tab at the door as
/// `banda act` reaches it; with no window holding the road, in this
/// machine's own window's, which the tab's never changes (#4637).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn banda_opens_a_pane_at_the_device_where_its_person_is() {
    let engine = start_with_an_agent();
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let open = |dir: &str| {
        let pane = json!({ "project": work, "kind": "files.tree", "args": { "dir": dir } });
        let opened = engine.banda(&["call", "workspaces.open", "--params", &pane.to_string()]);
        assert!(opened["ok"]["pane"].is_string(), "{opened}");
    };
    // The folders of the Files Panes an arrangement shows.
    let shown = |listed: &Value| -> Vec<String> {
        let workspaces = listed["ok"]["workspaces"].as_array().unwrap();
        (workspaces.iter())
            .flat_map(|one| one["columns"].as_array().unwrap())
            .flat_map(|column| column["panes"].as_array().unwrap())
            .filter(|pane| pane["kind"] == "files.tree")
            .map(|pane| pane["args"]["dir"].as_str().unwrap().to_owned())
            .collect()
    };
    let here = || shown(&engine.banda(&["call", "workspaces.list"]));

    // No window holds the road: this machine's own window's.
    open("one");
    assert_eq!(here(), ["one"]);

    // The Person's tab at the door takes the road, and they touch it.
    let key = key();
    let add = [
        "devices",
        "add",
        "--key",
        &public(&key),
        "--kind",
        "cli",
        "--name",
        "tab",
    ];
    let added = engine.banda(&add);
    let (mut tab, welcome) = come_in_from(engine.door(), &added["ok"]["id"], &key, None).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let road = json!({ "type": "stream", "id": 1, "method": "window.requests", "params": { "can": ["act"] } });
    let held = called(&mut tab, road).await;
    assert_eq!(held["ok"]["stream"], 1, "{held}");
    let touched = called(
        &mut tab,
        json!({ "type": "call", "id": 2, "method": "window.touched" }),
    )
    .await;
    assert!(touched.get("error").is_none(), "{touched}");
    open("two");
    let list = json!({ "type": "call", "id": 3, "method": "workspaces.list" });
    assert_eq!(shown(&called(&mut tab, list).await), ["two"], "the tab's");

    // The tab gone, `banda` is at this machine's own window again, whose
    // arrangement the tab's Pane never reached.
    drop(tab);
    let again = common::wait_for(Duration::from_secs(5), || (here() == ["one"]).then_some(()));
    assert!(again.is_some(), "banda at this machine's own window again");
}
