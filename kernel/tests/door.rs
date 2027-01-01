//! The door through its interface (ADR 0124): a machine with a host key
//! and the devices it paired, and devices that come in over a WebSocket by
//! their own keys.

use banda_kernel::devices::{
    self, Asked, Asking, Came, Device, Devices, Guest, NewMember, PROTOCOLS, ask_message,
    challenge_message, code, goodbye_message, hello_message, paired_message, welcome_message,
};
use banda_kernel::{
    Call, DeviceId, Kernel, Kind, Module, PersonId, ProjectId, Refusal, Right, Scope,
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::StreamExt;
use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// The newest protocol this build speaks.
const PROTOCOL: u32 = PROTOCOLS.max;

mod common;
use common::{Socket, next, say};

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

fn key() -> Ed25519KeyPair {
    let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap()
}

fn public(key: &Ed25519KeyPair) -> [u8; 32] {
    key.public_key().as_ref().try_into().unwrap()
}

/// A machine's host key and the devices it paired, as an engine keeps
/// them.
#[derive(Clone)]
struct Paired {
    host: Arc<Ed25519KeyPair>,
    known: Arc<Mutex<HashMap<DeviceId, Device>>>,
    removals: Arc<tokio::sync::watch::Sender<u64>>,
    /// The proved hellos refused as revoked.
    refused: Arc<Mutex<Vec<Proof>>>,
    /// The devices that ask, each with who hears its answer.
    asking: Arc<Mutex<Vec<Waiting>>>,
    /// The codes the door said wait no more.
    left: Arc<Mutex<Vec<String>>>,
    /// Each id a device had before, with the one that stands for it now.
    moved: Arc<Mutex<HashMap<DeviceId, DeviceId>>>,
    /// Where the network of a desktop that asks comes, by its code: the
    /// port takes the network of each (#2771).
    networks: Arc<Mutex<HashMap<String, Network>>>,
    /// Whether the roads let in who came by an invitation.
    roads: Arc<tokio::sync::watch::Sender<bool>>,
}

/// Hears the network a device brings, as it sent it, or none.
type Network = tokio::sync::oneshot::Receiver<Option<Value>>;

type Proof = (DeviceId, [u8; 32]);

/// A device's asking, and who hears the Person's answer to it.
type Waiting = (Asking, tokio::sync::oneshot::Sender<Result<Came, Refusal>>);

impl Paired {
    /// The asking with `code`, taken out to be answered.
    fn asked(&self, code: &str) -> Waiting {
        let mut asking = self.asking.lock().unwrap();
        let at = asking.iter().position(|(one, _)| one.code == code);
        asking.remove(at.expect("a device asks with this code"))
    }

    fn pair(&self, key: &Ed25519KeyPair, person: PersonId, origin: Option<&str>) -> DeviceId {
        let id = DeviceId::new();
        let device = Device {
            key: public(key),
            person,
            origin: origin.map(str::to_owned),
            removed: false,
            guest: None,
        };
        self.known.lock().unwrap().insert(id, device);
        id
    }

    /// Expects another machine, by its host key, as an engine does: a
    /// guest in `project` until `until`.
    fn expect(
        &self,
        key: &Ed25519KeyPair,
        person: PersonId,
        project: ProjectId,
        until: i64,
    ) -> DeviceId {
        let id = self.pair(key, person, None);
        let guest = Some(Guest {
            project,
            until,
            of: banda_kernel::access::GuestFor::Module,
        });
        (self.known.lock().unwrap().get_mut(&id).unwrap()).guest = guest;
        id
    }

    /// Meets a machine of the network, by its host key, as an engine
    /// does: a guest in `nowhere`, a Project that is no one's work.
    fn meet(&self, key: &Ed25519KeyPair, person: PersonId, nowhere: ProjectId) -> DeviceId {
        let id = self.pair(key, person, None);
        let guest = Some(Guest {
            project: nowhere,
            until: banda_kernel::now_ms() + 60_000,
            of: banda_kernel::access::GuestFor::Network,
        });
        (self.known.lock().unwrap().get_mut(&id).unwrap()).guest = guest;
        id
    }

    /// Expects a guest no more: its record goes, then its sessions hear.
    fn forget(&self, id: DeviceId) {
        self.known.lock().unwrap().remove(&id);
        self.removals.send_modify(|removed| *removed += 1);
    }

    /// Removes a device as an engine does: its record says so, then its
    /// sessions hear.
    fn remove(&self, id: DeviceId) {
        (self.known.lock().unwrap().get_mut(&id).unwrap()).removed = true;
        self.removals.send_modify(|removed| *removed += 1);
    }
}

impl Devices for Paired {
    fn host_key(&self) -> [u8; 32] {
        public(&self.host)
    }

    fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.host.sign(message).as_ref().try_into().unwrap()
    }

    fn device(&self, id: DeviceId) -> Option<Device> {
        self.known.lock().unwrap().get(&id).cloned()
    }

    fn stands_for(&self, id: DeviceId) -> DeviceId {
        self.moved.lock().unwrap().get(&id).copied().unwrap_or(id)
    }

    fn removed_keys(&self) -> Vec<[u8; 32]> {
        let known = self.known.lock().unwrap();
        (known.values().filter(|one| one.removed).map(|one| one.key)).collect()
    }

    fn refused_revoked(&self, id: DeviceId, key: &[u8; 32]) {
        self.refused.lock().unwrap().push((id, *key));
    }

    fn removals(&self) -> tokio::sync::watch::Receiver<u64> {
        self.removals.subscribe()
    }

    fn ask(&self, asking: Asking) -> Result<Asked, Refusal> {
        if asking.name == "one too many" {
            return Err(Refusal::conflict("Too many devices ask."));
        }
        let (answer, heard) = tokio::sync::oneshot::channel();
        let network = (asking.kind == "desktop").then(|| {
            let (sent, brought) = tokio::sync::oneshot::channel();
            (self.networks.lock().unwrap()).insert(asking.code.clone(), brought);
            sent
        });
        self.asking.lock().unwrap().push((asking, answer));
        Ok(Asked {
            until: banda_kernel::now_ms() + 60_000,
            answer: heard,
            network,
        })
    }

    fn left(&self, code: &str) {
        self.left.lock().unwrap().push(code.to_owned());
    }

    fn unpaired(&self, id: DeviceId) {
        self.forget(id);
    }

    fn reaches(&self, _: DeviceId) -> futures::future::BoxFuture<'static, ()> {
        let mut roads = self.roads.subscribe();
        Box::pin(async move {
            let _ = roads.wait_for(|let_in| *let_in).await;
        })
    }
}

/// `seen.device` answers the device its caller's session came by, and
/// `seen.govern`, which needs `Administer`, too, as `seen.raise` does,
/// which needs `Read` and asks `Administer` as it runs: a guest reaches
/// them and `seen.leave`. `seen.late` answers as `device` does, a second
/// later. Its streams say a piece again and again while they are heard:
/// `seen.looks` needs `Read`, and `seen.runs` needs `Run`. One asked with
/// `gone` is refused as not there, and one with a `mark` is told in
/// [`MARKED`]. `seen.say` writes the fact `kind` with its params; its
/// manifest gives readers those of the kind `open`, and their device's, and
/// says a fact that names a `person` is theirs alone, but of the kind `cue`.
struct Seen;

/// The `mark` of each stream of [`Seen`] asked with one, as it opened.
static MARKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// How often [`Seen`] opened a stream marked `mark`.
fn marked(mark: &str) -> usize {
    let all = MARKED.lock().unwrap();
    all.iter().filter(|one| *one == mark).count()
}

#[async_trait::async_trait]
impl Module for Seen {
    fn name(&self) -> &'static str {
        "seen"
    }

    fn manifest(&self) -> &'static str {
        "[readers]\nkinds = [\"open\"]\nwhose = \"device\"\n\
         [own]\nwhose = \"person\"\nopen = [\"cue\"]\n"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "device" | "leave" | "raise" | "late" | "looks" => Some(Right::Read),
            "runs" => Some(Right::Run),
            "say" => Some(Right::Write),
            "govern" => Some(Right::Administer),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "device" | "leave" | "govern" | "raise" | "late" => Some(Kind::Call),
            "looks" | "runs" => Some(Kind::Stream),
            "say" => Some(Kind::Command),
            _ => None,
        }
    }

    fn guests_reach(&self, method: &str) -> bool {
        matches!(method, "leave" | "govern" | "raise")
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        if method == "say" {
            let by = call.participant();
            let says = call.command(move |tx| {
                tx.say(Raw(params["kind"].as_str().unwrap(), &params), None, by)?;
                Ok(())
            });
            says.await?;
            return Ok(Value::Null);
        }
        if method == "raise" {
            call.allowed(Right::Administer).await?;
        }
        if method == "late" {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Ok(json!({ "device": call.device(), "participant": call.participant() }))
    }

    async fn stream(
        &self,
        _: Call,
        _: &str,
        params: Value,
    ) -> Result<banda_kernel::Stream, Refusal> {
        if params["gone"] == true {
            return Err(Refusal::new(banda_kernel::Code::NotFound, "It is gone."));
        }
        if let Some(mark) = params["mark"].as_str() {
            MARKED.lock().unwrap().push(mark.to_owned());
        }
        let (say, pieces) = tokio::sync::mpsc::channel(1);
        tokio::spawn(async move {
            while say.send(json!({})).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        Ok(pieces)
    }
}

/// A Project's module with what a move needs, `carry.take`, which a guest
/// reaches, and `carry.peek`, which it does not. Each answers the Project
/// it ran in. `carry.hand`, which a guest reaches too, delivers into the
/// Project its `to` names: `carry.seize`, which needs `Administer`, or
/// `carry.lift`, which needs `Read` and asks `Administer` as it runs.
/// `carry.stood` takes another machine's own word alone (ADR 0182).
struct Carry;

#[async_trait::async_trait]
impl Module for Carry {
    fn name(&self) -> &'static str {
        "carry"
    }

    fn scope(&self) -> Scope {
        Scope::Project
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "take" | "peek" | "hand" => Some(Right::Run),
            "brought" | "kept" | "stood" => Some(Right::Write),
            "seize" => Some(Right::Administer),
            "lift" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "take" | "peek" | "hand" | "lift" => Some(Kind::Call),
            "brought" | "kept" | "seize" | "stood" => Some(Kind::Command),
            _ => None,
        }
    }

    fn guests_reach(&self, method: &str) -> bool {
        matches!(method, "take" | "hand")
    }

    fn arrives(&self, method: &str) -> banda_kernel::Arrives {
        match method {
            "brought" | "seize" | "lift" => banda_kernel::Arrives::FromProjects,
            "stood" => banda_kernel::Arrives::FromMachines,
            _ => banda_kernel::Arrives::Not,
        }
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        if method == "hand" {
            let to = serde_json::from_value(params["to"].clone()).unwrap_or_default();
            let at = params["at"].as_str().unwrap();
            let author = call.participant();
            let project = call.project();
            return match at {
                "seize" => {
                    let id = banda_kernel::CommandId::new();
                    Ok(project.deliver(to, id, at, author, None, json!({})).await?)
                }
                _ => {
                    // Those that answered: one refused gives null.
                    let read = project.read_everywhere(at, author, json!({})).await;
                    let answered = read.here.iter().filter(|one| !one.is_null()).count();
                    Ok(json!({ "read": answered }))
                }
            };
        }
        if method == "lift" {
            call.allowed(Right::Administer).await?;
        }
        if method == "stood" {
            return Ok(json!({
                "author": call.participant(),
                "person": call.person(),
                "machine": call.delivered_from_machine(),
                "reads": call.allowed(Right::Read).await.is_ok(),
            }));
        }
        if method == "brought" {
            return Ok(json!({
                "project": call.project().id(),
                "author": call.participant(),
                "from": call.delivered_from(),
                "machine": call.delivered_from_machine(),
                "text": params["text"],
                "at": banda_kernel::now_ms(),
            }));
        }
        Ok(json!({ "project": call.project().id(), "device": call.device() }))
    }
}

/// A machine with a door, and one device paired from Banda's window.
struct World {
    _root: tempfile::TempDir,
    owner: PersonId,
    paired: Paired,
    kernel: Arc<Kernel>,
    address: std::net::SocketAddr,
    device: DeviceId,
    key: Ed25519KeyPair,
}

const WINDOW: &str = "app://banda";

async fn world() -> World {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let paired = Paired {
        host: Arc::new(key()),
        known: Default::default(),
        removals: Arc::new(tokio::sync::watch::channel(0).0),
        asking: Default::default(),
        left: Default::default(),
        moved: Default::default(),
        refused: Default::default(),
        networks: Default::default(),
        roads: Arc::new(tokio::sync::watch::channel(true).0),
    };
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .machine(root.path().join(".machine"))
        .module(Seen)
        .module(Carry)
        .open()
        .await
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    // An upload beside it, as the engine serves a file's bytes there.
    let up = axum::routing::post(|body: axum::body::Bytes| async move { body.len().to_string() });
    let door = devices::router(kernel.clone(), paired.clone(), "test").route("/up", up);
    // As the engine serves it: its TCP port as `Pipes`, held to the
    // door's bounds before a key is proved (#3376).
    let door = door.into_make_service_with_connect_info::<devices::Knock>();
    tokio::spawn(async move {
        axum::serve(devices::Pipes::from(listener), door)
            .await
            .unwrap()
    });
    let key = key();
    let device = paired.pair(&key, owner, Some(WINDOW));
    World {
        _root: root,
        owner,
        paired,
        kernel,
        address,
        device,
        key,
    }
}

/// A connection to the door from a page of `origin`, and its challenge.
async fn knock(address: std::net::SocketAddr, origin: Option<&str>) -> (Socket, Value) {
    let (socket, challenge) = knocked(address, origin).await;
    assert_eq!(challenge["type"], "challenge");
    (socket, challenge)
}

/// The first frame a new connection to the door at `address`, from a
/// page of `origin`, hears: a challenge, or a goodbye.
async fn knocked(address: std::net::SocketAddr, origin: Option<&str>) -> (Socket, Value) {
    let mut request = format!("ws://{address}/ws").into_client_request().unwrap();
    if let Some(origin) = origin {
        (request.headers_mut()).insert("origin", origin.parse().unwrap());
    }
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let first = next(&mut socket).await;
    (socket, first)
}

const NONCE: &str = "a-nonce-of-the-device";

/// The `hello` of `device`, signed by `key` over what `challenge` said,
/// for a page of `origin`.
fn hello(device: DeviceId, key: &Ed25519KeyPair, challenge: &Value, origin: &str) -> Value {
    let message = hello_message(
        challenge["nonce"].as_str().unwrap(),
        challenge["host_key"].as_str().unwrap(),
        origin,
        NONCE,
    );
    json!({
        "type": "hello",
        "protocol": { "min": PROTOCOL, "max": PROTOCOL },
        "device": device,
        "nonce": NONCE,
        "sig": URL_SAFE_NO_PAD.encode(key.sign(message.as_bytes())),
    })
}

/// Whether `sig` is `key`'s signature of `message`.
fn signed(key: [u8; 32], message: &str, sig: &Value) -> bool {
    let sig = URL_SAFE_NO_PAD.decode(sig.as_str().unwrap()).unwrap();
    UnparsedPublicKey::new(&ED25519, key)
        .verify(message.as_bytes(), &sig)
        .is_ok()
}

/// Whether `goodbye` is the machine's own word to `hello`, as the door
/// heard it after `challenge` from a page of `origin`: signed by `host`.
fn the_machine_s(
    host: [u8; 32],
    challenge: &Value,
    origin: &str,
    hello: &Value,
    goodbye: &Value,
) -> bool {
    let reason: Refusal = serde_json::from_value(goodbye["reason"].clone()).unwrap();
    let said = goodbye_message(
        challenge["nonce"].as_str().unwrap(),
        origin,
        &serde_json::from_value(hello.clone()).unwrap(),
        &reason,
    );
    goodbye
        .get("sig")
        .is_some_and(|sig| signed(host, &said, sig))
}

#[tokio::test]
async fn a_paired_device_comes_in_by_its_key_and_the_host_proves_its_own() {
    let world = world().await;
    let host = world.paired.host_key();
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;

    // The door speaks first, and signs what it says with the host key.
    let host_key = challenge["host_key"].as_str().unwrap();
    assert_eq!(host_key, URL_SAFE_NO_PAD.encode(host));
    let nonce = challenge["nonce"].as_str().unwrap();
    assert_eq!(URL_SAFE_NO_PAD.decode(nonce).unwrap().len(), 32);
    assert_eq!(challenge["protocol"], json!(PROTOCOLS));
    let time = challenge["time"].as_i64().unwrap();
    let said = challenge_message(nonce, host_key, time, PROTOCOLS);
    assert!(signed(host, &said, &challenge["sig"]));

    say(
        &mut socket,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    let welcome = next(&mut socket).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["protocol"], PROTOCOL);
    let door = &welcome["door"];
    assert_eq!(door["host_key"], host_key);
    assert_eq!(door["device"], json!(world.device));
    // Signed over the device's own nonce: no pipe that repeats an old
    // challenge makes it.
    let proved = welcome_message(NONCE, world.device);
    assert!(signed(host, &proved, &door["sig"]));
    assert!(!signed(public(&key()), &proved, &door["sig"]));

    // From here the frames are the API's, and the device is the Person
    // who paired it: every call names it.
    say(
        &mut socket,
        json!({ "type": "call", "id": 1, "method": "seen.device" }),
    )
    .await;
    let seen = next(&mut socket).await;
    assert_eq!(seen["ok"]["device"], json!(world.device), "{seen}");
    assert_eq!(seen["ok"]["participant"]["id"], json!(world.owner));
    let creating = json!({
        "type": "call", "id": 2, "method": "projects.create",
        "command": banda_kernel::CommandId::new(), "params": { "name": "Work" }
    });
    say(&mut socket, creating).await;
    assert_eq!(next(&mut socket).await["ok"]["name"], "Work");
}

#[tokio::test]
async fn a_device_that_says_strict_at_the_door_is_refused_a_parameter_a_method_does_not_take() {
    // ADR 0183, decision 9: the window asks it, so an engine refuses what
    // it does not know rather than drop it.
    let world = world().await;
    for strict in [false, true] {
        let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
        let mut said = hello(world.device, &world.key, &challenge, WINDOW);
        if strict {
            said["strict"] = json!(true);
        }
        say(&mut socket, said).await;
        assert_eq!(next(&mut socket).await["type"], "welcome");
        let call =
            json!({ "type": "call", "method": "projects.list", "params": { "role": "viewer" } });
        let answer = asked(&mut socket, 1, call).await;
        if strict {
            assert_eq!(answer["error"]["code"], "invalid", "{answer}");
            let words = answer["error"]["message"].as_str().unwrap();
            assert!(words.contains("do not fit"), "{words}");
        } else {
            assert!(answer["ok"].is_array(), "{answer}");
        }
    }
}

#[tokio::test]
async fn the_door_takes_no_owner_s_secret_and_no_pass() {
    let world = world().await;
    // The API's `hello`: a token, as the owner's secret and a pass are.
    for token in ["secret", "bp_an-agents-pass"] {
        let (mut socket, _) = knock(world.address, Some(WINDOW)).await;
        let api = json!({ "type": "hello", "protocol": PROTOCOL, "token": token });
        say(&mut socket, api).await;
        let goodbye = next(&mut socket).await;
        assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
        assert_eq!(goodbye["reason"]["code"], "forbidden");
        // It said no `hello` the door could read: nothing to sign over.
        assert!(goodbye.get("sig").is_none(), "{goodbye}");
    }
}

#[tokio::test]
async fn a_hello_that_does_not_fit_this_connection_this_machine_and_its_origin_is_refused() {
    let world = world().await;
    let refused = async |origin: Option<&str>, hello: &dyn Fn(&Value) -> Value| {
        let (mut socket, challenge) = knock(world.address, origin).await;
        say(&mut socket, hello(&challenge)).await;
        let goodbye = next(&mut socket).await;
        assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
        assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    };
    let (device, key) = (world.device, &world.key);

    // Heard on another connection: its nonce is not this one's.
    let (_other, heard) = knock(world.address, Some(WINDOW)).await;
    let replayed = hello(device, key, &heard, WINDOW);
    refused(Some(WINDOW), &|_| replayed.clone()).await;

    // Signed for another machine's host key.
    let elsewhere = URL_SAFE_NO_PAD.encode(public(&self::key()));
    refused(Some(WINDOW), &|challenge| {
        let carried = json!({ "nonce": challenge["nonce"], "host_key": elsewhere });
        hello(device, key, &carried, WINDOW)
    })
    .await;

    // From a page elsewhere, whatever origin it signs: the device paired
    // from Banda's window.
    let page = "https://elsewhere.example";
    refused(Some(page), &|challenge| hello(device, key, challenge, page)).await;
    refused(Some(page), &|challenge| {
        hello(device, key, challenge, WINDOW)
    })
    .await;
    refused(None, &|challenge| hello(device, key, challenge, "")).await;

    // Another key, and a device this machine never paired.
    let stranger = self::key();
    refused(Some(WINDOW), &|challenge| {
        hello(device, &stranger, challenge, WINDOW)
    })
    .await;
    refused(Some(WINDOW), &|challenge| {
        hello(DeviceId::new(), key, challenge, WINDOW)
    })
    .await;
}

#[tokio::test]
async fn a_device_whose_protocols_this_engine_does_not_speak_is_told_which_it_does() {
    let world = world().await;
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
    let mut newer = hello(world.device, &world.key, &challenge, WINDOW);
    newer["protocol"] = json!({ "min": PROTOCOL + 1, "max": PROTOCOL + 3 });
    say(&mut socket, newer).await;
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "protocol", "{goodbye}");

    // A range that holds this engine's is welcomed at the newest both speak.
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
    let mut wider = hello(world.device, &world.key, &challenge, WINDOW);
    wider["protocol"] = json!({ "min": 0, "max": PROTOCOL + 3 });
    say(&mut socket, wider).await;
    assert_eq!(next(&mut socket).await["protocol"], PROTOCOL);
}

#[tokio::test]
async fn a_removed_device_loses_its_sessions_at_once_and_opens_no_other() {
    let world = world().await;
    let (mut socket, mine) = knock(world.address, Some(WINDOW)).await;
    let came = hello(world.device, &world.key, &mine, WINDOW);
    say(&mut socket, came.clone()).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    // Another device's session goes on.
    let other_key = key();
    let other = world.paired.pair(&other_key, world.owner, None);
    let (mut theirs, challenge) = knock(world.address, None).await;
    say(&mut theirs, hello(other, &other_key, &challenge, "")).await;
    assert_eq!(next(&mut theirs).await["type"], "welcome");

    world.paired.remove(world.device);
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
    assert_eq!(goodbye["reason"]["code"], "revoked");
    // The machine's own word, by its host key, to the `hello` this very
    // connection said: a device forgets its key on nothing less.
    let host = world.paired.host_key();
    assert!(the_machine_s(host, &mine, WINDOW, &came, &goodbye));
    ends(&mut socket).await;

    say(
        &mut theirs,
        json!({ "type": "call", "id": 1, "method": "seen.device" }),
    )
    .await;
    assert_eq!(next(&mut theirs).await["ok"]["device"], json!(other));

    // It opens no other, and is told why, to pair again; whoever only
    // knows its ID is told no more than a stranger.
    let (mut again, challenge) = knock(world.address, Some(WINDOW)).await;
    let asked = hello(world.device, &world.key, &challenge, WINDOW);
    say(&mut again, asked.clone()).await;
    let refused = next(&mut again).await;
    assert_eq!(refused["reason"]["code"], "revoked");
    assert!(the_machine_s(host, &challenge, WINDOW, &asked, &refused));
    // Said to this `hello` alone: not to the one of its session before,
    // though both carry the same nonce here.
    assert!(!the_machine_s(host, &mine, WINDOW, &came, &refused));

    let (mut posing, challenge) = knock(world.address, Some(WINDOW)).await;
    let posed = hello(world.device, &key(), &challenge, WINDOW);
    say(&mut posing, posed.clone()).await;
    let stranger = next(&mut posing).await;
    assert_eq!(stranger["reason"]["code"], "forbidden");
    // Signed for what it was said to: a `hello` a pipe changed on its way
    // gets a `goodbye` its device does not take for the machine's word.
    assert!(the_machine_s(host, &challenge, WINDOW, &posed, &stranger));
    let real = hello(world.device, &world.key, &challenge, WINDOW);
    assert!(!the_machine_s(host, &challenge, WINDOW, &real, &stranger));

    // An ID this machine never paired, by the key it removed, as a window
    // paired again on its own machine, is told it was removed too; by a
    // key it never knew, it is a stranger (ADR 0164, decision 7).
    let (mut anew, challenge) = knock(world.address, Some(WINDOW)).await;
    let fresh = DeviceId::new();
    let asked = hello(fresh, &world.key, &challenge, WINDOW);
    say(&mut anew, asked).await;
    assert_eq!(next(&mut anew).await["reason"]["code"], "revoked");
    let (mut unknown, challenge) = knock(world.address, Some(WINDOW)).await;
    let asked = hello(DeviceId::new(), &key(), &challenge, WINDOW);
    say(&mut unknown, asked).await;
    assert_eq!(next(&mut unknown).await["reason"]["code"], "forbidden");

    // Neither the lost session nor either failed proof is a refused hello
    // of a removed device.
    let key = public(&world.key);
    assert_eq!(
        *world.paired.refused.lock().unwrap(),
        [(world.device, key), (fresh, key)]
    );
}

#[tokio::test]
async fn a_device_moved_to_another_id_as_its_machine_joins_a_network_comes_in_by_that_id_alone() {
    // ADR 0164; #2775: the network knows this window's key by another id,
    // and the joining machine's record of it moves there.
    let world = world().await;
    let (mut socket, mine) = knock(world.address, Some(WINDOW)).await;
    say(&mut socket, hello(world.device, &world.key, &mine, WINDOW)).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");

    let moved = DeviceId::new();
    {
        let mut known = world.paired.known.lock().unwrap();
        let device = known.remove(&world.device).unwrap();
        known.insert(moved, device);
    }
    world.paired.removals.send_modify(|removed| *removed += 1);
    // The session of the id it had ends as a removed one's: its window
    // pairs anew by that word.
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");

    let (mut old, challenge) = knock(world.address, Some(WINDOW)).await;
    say(
        &mut old,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut old).await["reason"]["code"], "forbidden");
    let (mut new, challenge) = knock(world.address, Some(WINDOW)).await;
    say(&mut new, hello(moved, &world.key, &challenge, WINDOW)).await;
    assert_eq!(next(&mut new).await["type"], "welcome");
}

/// A device known by another id since two machines' logs met comes in by
/// the one it knows, as the device it stands for now and by that device's
/// key alone; its session by it ends with no word, to come again (#4698).
#[tokio::test]
async fn a_device_known_by_another_id_since_two_logs_met_comes_in_by_the_one_it_knows() {
    let world = world().await;
    let (mut socket, mine) = knock(world.address, Some(WINDOW)).await;
    say(&mut socket, hello(world.device, &world.key, &mine, WINDOW)).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");

    let now = DeviceId::new();
    {
        let mut known = world.paired.known.lock().unwrap();
        let device = known.remove(&world.device).unwrap();
        known.insert(now, device);
    }
    (world.paired.moved.lock().unwrap()).insert(world.device, now);
    world.paired.removals.send_modify(|removed| *removed += 1);
    // No goodbye, which would leave it refused: a lost session, come again.
    ends(&mut socket).await;

    let (mut again, challenge) = knock(world.address, Some(WINDOW)).await;
    say(
        &mut again,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    let welcome = next(&mut again).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    // The door proves the id it said, which is the one it knows.
    assert_eq!(welcome["door"]["device"], json!(world.device));
    let call = json!({ "type": "call", "id": 1, "method": "seen.device" });
    say(&mut again, call).await;
    assert_eq!(next(&mut again).await["ok"]["device"], json!(now));

    // By another device's key, it is a stranger: the id it had reaches no
    // key but its own.
    let other_key = key();
    world.paired.pair(&other_key, world.owner, Some(WINDOW));
    let (mut posing, challenge) = knock(world.address, Some(WINDOW)).await;
    say(
        &mut posing,
        hello(world.device, &other_key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut posing).await["reason"]["code"], "forbidden");
    // Removed since, it is told so by the id it had too.
    world.paired.remove(now);
    let (mut gone, challenge) = knock(world.address, Some(WINDOW)).await;
    say(
        &mut gone,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut gone).await["reason"]["code"], "revoked");
}

#[tokio::test]
async fn a_goodbye_is_signed_only_to_a_hello_that_reads_as_text() {
    let world = world().await;
    let host = world.paired.host_key();
    // A range this engine does not speak is refused in the machine's word.
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
    let mut newer = hello(world.device, &world.key, &challenge, WINDOW);
    newer["protocol"] = json!({ "min": PROTOCOL + 1, "max": PROTOCOL + 3 });
    say(&mut socket, newer.clone()).await;
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "protocol");
    assert!(the_machine_s(host, &challenge, WINDOW, &newer, &goodbye));

    // A nonce that is no one line of text is signed over by nothing.
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
    let mut odd = hello(world.device, &world.key, &challenge, WINDOW);
    odd["nonce"] = json!("two\nlines");
    say(&mut socket, odd).await;
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden");
    assert!(goodbye.get("sig").is_none(), "{goodbye}");
}

#[tokio::test]
async fn a_device_removed_as_it_comes_in_gets_no_session_that_outlives_it() {
    // Removed between its `hello` and its `welcome`, or just after: the
    // session hears of removals from before its record was read.
    let world = world().await;
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
    world.paired.remove(world.device);
    say(
        &mut socket,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut socket).await["reason"]["code"], "revoked");
}

/// The `ask` of a device that holds `key`, named `name`, a `kind`, for a
/// page of `origin`, signed over what `challenge` said.
fn ask(key: &Ed25519KeyPair, name: &str, kind: &str, challenge: &Value, origin: &str) -> Value {
    let said = URL_SAFE_NO_PAD.encode(public(key));
    let message = ask_message(
        challenge["nonce"].as_str().unwrap(),
        challenge["host_key"].as_str().unwrap(),
        origin,
        &said,
        kind,
        name,
    );
    json!({
        "type": "ask",
        "key": said,
        "name": name,
        "kind": kind,
        "sig": URL_SAFE_NO_PAD.encode(key.sign(message.as_bytes())),
    })
}

const BROWSER: &str = "https://arc.example";

#[tokio::test]
async fn a_device_asks_at_the_door_and_is_paired_once_the_person_allows_its_code() {
    let world = world().await;
    let host = world.paired.host_key();
    let phone = key();
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(
        &mut socket,
        ask(
            &phone,
            "Safari on Roma's Mac",
            "browser",
            &challenge,
            BROWSER,
        ),
    )
    .await;
    // The door keeps it, and says the code both screens show: eight
    // letters from its key and this connection's nonce.
    let asked = next(&mut socket).await;
    assert_eq!(asked["type"], "asked");
    let said = asked["code"].as_str().unwrap().to_owned();
    assert_eq!(
        said,
        code(&public(&phone), challenge["nonce"].as_str().unwrap())
    );
    assert_eq!(said.len(), 9);
    assert!(
        said.chars()
            .all(|letter| letter == '-' || "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(letter)),
        "{said}"
    );
    assert!(asked["until"].as_i64().unwrap() > banda_kernel::now_ms());
    let (asking, answer) = world.paired.asked(&said);
    assert_eq!(asking.name, "Safari on Roma's Mac");
    assert_eq!(asking.kind, "browser");
    assert_eq!(asking.key, public(&phone));
    assert_eq!(asking.origin.as_deref(), Some(BROWSER));

    // Allowed: it hears the device it is here, in the machine's own word.
    let device = world.paired.pair(&phone, world.owner, Some(BROWSER));
    answer.send(Ok(device.into())).unwrap();
    let paired = next(&mut socket).await;
    assert_eq!(paired["type"], "paired");
    assert_eq!(paired["device"], json!(device));
    let message = paired_message(
        challenge["nonce"].as_str().unwrap(),
        &URL_SAFE_NO_PAD.encode(public(&phone)),
        device,
    );
    assert!(signed(host, &message, &paired["sig"]));

    // And comes in again, as any paired device does.
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(&mut socket, hello(device, &phone, &challenge, BROWSER)).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
}

#[tokio::test]
async fn an_asking_refused_or_out_of_time_or_not_its_own_gets_a_goodbye_and_one_that_leaves_is_forgotten()
 {
    let world = world().await;
    let phone = key();
    let asks = |challenge: &Value| ask(&phone, "iPhone", "phone", challenge, BROWSER);

    // Refused by the Person.
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(&mut socket, asks(&challenge)).await;
    let said = next(&mut socket).await["code"].as_str().unwrap().to_owned();
    world
        .paired
        .asked(&said)
        .1
        .send(Err(Refusal::forbidden(
            "This device was not allowed to join this machine.",
        )))
        .unwrap();
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["type"], "goodbye");
    assert_eq!(goodbye["reason"]["code"], "forbidden");

    // Let go of unanswered, as its time ran out where it was kept.
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(&mut socket, asks(&challenge)).await;
    let said = next(&mut socket).await["code"].as_str().unwrap().to_owned();
    drop(world.paired.asked(&said));
    assert_eq!(next(&mut socket).await["reason"]["code"], "expired");

    // Kept by no one: the machine's own word why.
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(
        &mut socket,
        ask(&phone, "one too many", "phone", &challenge, BROWSER),
    )
    .await;
    assert_eq!(next(&mut socket).await["reason"]["code"], "conflict");

    // Each of these asks in a way the door does not take: signed for
    // another page, by another key, as a kind that is no word, or by a
    // name that is no name.
    let other = key();
    type Wrong = fn(&Ed25519KeyPair, &Ed25519KeyPair, &Value) -> Value;
    let wrongs: [Wrong; 7] = [
        |phone, _, challenge| ask(phone, "iPhone ", "phone", challenge, BROWSER),
        // A mark that turns the text's direction, hidden in the name.
        |phone, _, challenge| ask(phone, "iPhone\u{202E}enohPi", "phone", challenge, BROWSER),
        |phone, _, challenge| {
            ask(
                phone,
                "iPhone",
                "phone",
                challenge,
                "https://elsewhere.example",
            )
        },
        |phone, other, challenge| {
            let mut asks = ask(other, "iPhone", "phone", challenge, BROWSER);
            asks["key"] = json!(URL_SAFE_NO_PAD.encode(public(phone)));
            asks
        },
        |phone, _, challenge| ask(phone, "iPhone", "two words", challenge, BROWSER),
        |phone, _, challenge| ask(phone, "  ", "phone", challenge, BROWSER),
        |phone, _, challenge| ask(phone, "two\nlines", "phone", challenge, BROWSER),
    ];
    for wrong in wrongs {
        let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
        say(&mut socket, wrong(&phone, &other, &challenge)).await;
        let goodbye = next(&mut socket).await;
        assert_eq!(goodbye["reason"]["code"], "invalid", "{goodbye}");
    }
    assert!(world.paired.asking.lock().unwrap().is_empty());
    // A page of an origin too long to be one is not heard either.
    let long = format!("https://{}.example", "a".repeat(200));
    let (mut socket, challenge) = knock(world.address, Some(&long)).await;
    say(
        &mut socket,
        ask(&phone, "iPhone", "phone", &challenge, &long),
    )
    .await;
    assert_eq!(next(&mut socket).await["reason"]["code"], "invalid");

    // What keeps a connection alive does not end its asking; the device
    // going does, and the door says so to who keeps it.
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(&mut socket, asks(&challenge)).await;
    let said = next(&mut socket).await["code"].as_str().unwrap().to_owned();
    futures::SinkExt::send(&mut socket, Message::Ping(Vec::new().into()))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!world.paired.left.lock().unwrap().contains(&said));
    drop(socket);
    let (_, mut answer) = world.paired.asked(&said);
    tokio::time::timeout(Duration::from_secs(5), answer.closed())
        .await
        .expect("the door lets go of an asking whose device went");
    for _ in 0..100 {
        if world.paired.left.lock().unwrap().contains(&said) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the door says an asking whose device went waits no more");
}

/// What the command `method` of the world's owner answers.
async fn commanded(world: &World, method: &str, params: Value) -> Value {
    let owner = banda_kernel::Participant::Person(world.owner);
    let command = Some(banda_kernel::CommandId::new());
    let answer = (world.kernel).call(owner, method, None, command, params);
    answer.await.unwrap()
}

/// A Project of the world's, made by its owner.
async fn project(world: &World, name: &str) -> ProjectId {
    let made = commanded(world, "projects.create", json!({ "name": name })).await;
    serde_json::from_value(made["id"].clone()).unwrap()
}

/// The connection ends, and says nothing more before.
async fn ends(socket: &mut Socket) {
    let last = tokio::time::timeout(Duration::from_secs(5), socket.next()).await;
    let last = last.expect("the connection ends");
    assert!(!matches!(last, Some(Ok(Message::Text(_)))), "{last:?}");
}

/// What the door answers the call `frame`, sent as `id`.
async fn asked(socket: &mut Socket, id: u64, mut frame: Value) -> Value {
    frame["id"] = json!(id);
    say(socket, frame).await;
    let answer = next(socket).await;
    assert_eq!(answer["id"], id, "{answer}");
    answer
}

#[tokio::test]
async fn a_machine_of_the_network_brings_a_command_of_its_project_as_its_agent_once() {
    let world = world().await;
    let (work, nowhere) = (
        project(&world, "Work").await,
        project(&world, "Nowhere").await,
    );
    let arc = key();
    let machine = world.paired.meet(&arc, world.owner, nowhere);
    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(machine, &arc, &challenge, "")).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");

    // What its Project delivers runs in the Project it names, as its
    // Agent's and never the Person's, and says where it came from: the
    // Project as the frame named it, the machine as its key did.
    let (from, author) = (ProjectId::new(), banda_kernel::AgentId::new());
    let command = banda_kernel::CommandId::new();
    let bring = |method: &str, to: ProjectId| {
        json!({
            "type": "call", "method": method, "project": to, "command": command,
            "carried": { "from": from, "author": author },
            "params": { "text": "count the files" },
        })
    };
    let first = asked(&mut socket, 1, bring("carry.brought", work)).await;
    let brought = &first["ok"];
    assert_eq!(brought["project"], json!(work), "{first}");
    assert_eq!(brought["author"], json!({ "kind": "agent", "id": author }));
    assert_eq!(brought["from"], json!(from));
    assert_eq!(brought["machine"], json!(machine));
    // Brought again under its command, it does not run again.
    let again = asked(&mut socket, 2, bring("carry.brought", work)).await;
    assert_eq!(again["ok"], first["ok"]);

    // Only a method that takes what another Project brings.
    let kept = asked(&mut socket, 3, bring("carry.kept", work)).await;
    assert_eq!(kept["error"]["code"], "forbidden", "{kept}");
    // A name no module has is no method, for good; and it names no Copy.
    let none = asked(&mut socket, 5, bring("nothing.brought", work)).await;
    assert_eq!(none["error"]["code"], "invalid", "{none}");
    let mut copied = bring("carry.brought", work);
    copied["copy"] = json!("fix-login");
    let none = asked(&mut socket, 6, copied).await;
    assert_eq!(none["error"]["code"], "invalid", "{none}");
    // Past its time it does not run; one that ran answers all the same.
    let mut late = bring("carry.brought", work);
    late["not_after"] = json!(1);
    let again = asked(&mut socket, 7, late.clone()).await;
    assert_eq!(again["ok"], first["ok"], "{again}");
    late["command"] = json!(banda_kernel::CommandId::new());
    let expired = asked(&mut socket, 8, late).await;
    assert_eq!(expired["error"]["code"], "expired", "{expired}");
    // With nothing carried, it is the guest it was: a Project's command
    // is not its to call.
    let mut plain = bring("carry.brought", work);
    plain.as_object_mut().unwrap().remove("carried");
    let refused = asked(&mut socket, 4, plain).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
}

#[tokio::test]
async fn a_machine_says_a_word_of_its_own_only_to_a_method_marked_for_it_and_as_no_person() {
    let world = world().await;
    let (work, nowhere) = (
        project(&world, "Work").await,
        project(&world, "Nowhere").await,
    );
    let arc = key();
    let machine = world.paired.meet(&arc, world.owner, nowhere);
    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(machine, &arc, &challenge, "")).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let say_it = |method: &str, carried: Value| {
        json!({
            "type": "call", "method": method, "project": work,
            "command": banda_kernel::CommandId::new(),
            "carried": carried,
            "params": { "pane": "a Pane of arc's" },
        })
    };
    let own = json!({ "from": ProjectId::new() });

    // In its own name it stands as the machine its key proved, as no
    // Person, and with no right of one: the mark is its whole right.
    let said = asked(&mut socket, 1, say_it("carry.stood", own.clone())).await;
    let stood = &said["ok"];
    assert_eq!(
        stood["author"],
        json!({ "kind": "machine", "id": machine }),
        "{said}"
    );
    assert_eq!(stood["machine"], json!(machine));
    assert_eq!(stood["person"], Value::Null);
    assert_eq!(stood["reads"], false);

    // A method not marked for it is refused, even one that takes an
    // Agent's word from another Project.
    for (id, method) in [(2, "carry.brought"), (3, "carry.kept"), (4, "carry.seize")] {
        let refused = asked(&mut socket, id, say_it(method, own.clone())).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{method}: {refused}");
    }
    let refused = asked(&mut socket, 5, say_it("carry.brought", own.clone())).await;
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("marked as coming from a machine"),
        "{message}"
    );

    // And an Agent's word never runs what is marked for a machine.
    let agents = json!({ "from": ProjectId::new(), "author": banda_kernel::AgentId::new() });
    let refused = asked(&mut socket, 6, say_it("carry.stood", agents)).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
}

#[tokio::test]
async fn only_a_machine_of_the_network_brings_a_command() {
    let world = world().await;
    let work = project(&world, "Work").await;
    let bring = json!({
        "type": "call", "method": "carry.brought", "project": work,
        "command": banda_kernel::CommandId::new(),
        "carried": { "from": ProjectId::new(), "author": banda_kernel::AgentId::new() },
        "params": { "text": "as the Person's device" },
    });
    // Not a device its Person paired, which is the Person's own.
    let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
    say(
        &mut socket,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let refused = asked(&mut socket, 1, bring.clone()).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    let said = refused["error"]["message"].as_str().unwrap();
    assert!(said.contains("machine of the Person's network"), "{said}");

    // Nor a machine expected for a move, in the very Project it is in.
    let arc = key();
    let until = banda_kernel::now_ms() + 60_000;
    let guest = world.paired.expect(&arc, world.owner, work, until);
    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(guest, &arc, &challenge, "")).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let refused = asked(&mut socket, 1, bring).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
}

#[tokio::test]
async fn a_guest_comes_in_by_its_host_key_and_calls_only_what_a_move_needs_in_its_project() {
    let world = world().await;
    let (work, other) = (
        project(&world, "Work").await,
        project(&world, "Other").await,
    );
    let arc = key();
    let until = banda_kernel::now_ms() + 60_000;
    let guest = world.paired.expect(&arc, world.owner, work, until);

    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(guest, &arc, &challenge, "")).await;
    let welcome = next(&mut socket).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["door"]["device"], json!(guest));

    // What a move needs runs, in the Project it was expected in, named
    // or not, as the Person, and names the guest.
    let call = |method: &str| json!({ "type": "call", "method": method });
    for named in [json!(work), Value::Null] {
        let mut take = call("carry.take");
        if !named.is_null() {
            take["project"] = named;
        }
        let took = asked(&mut socket, 1, take).await;
        assert_eq!(took["ok"], json!({ "project": work, "device": guest }));
    }
    // The machine's own method a guest reaches, too.
    let left = asked(&mut socket, 2, call("seen.leave")).await;
    assert_eq!(left["ok"]["device"], json!(guest), "{left}");
    assert_eq!(left["ok"]["participant"]["id"], json!(world.owner));

    // In no other Project.
    let mut elsewhere = call("carry.take");
    elsewhere["project"] = json!(other);
    let refused = asked(&mut socket, 3, elsewhere).await;
    assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    let words = refused["error"]["message"].as_str().unwrap();
    assert!(words.contains("only in the Project it was expected in"));

    // Nothing else: no other method of that module, none of another's,
    // none of the kernel's own, no stream and no log.
    let creating = json!({
        "type": "call", "method": "projects.create",
        "command": banda_kernel::CommandId::new(), "params": { "name": "Theirs" }
    });
    let frames = [
        call("carry.peek"),
        call("seen.device"),
        call("projects.list"),
        creating,
        json!({ "type": "stream", "method": "seen.leave" }),
        json!({ "type": "subscribe", "project": work, "after": 0 }),
    ];
    for frame in frames {
        let refused = asked(&mut socket, 4, frame.clone()).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{frame}: {refused}");
        let words = refused["error"]["message"].as_str().unwrap();
        assert!(
            words.contains("only what its move needs"),
            "{frame}: {words}"
        );
    }

    // A paired device is held to none of it.
    let (mut window, challenge) = knock(world.address, Some(WINDOW)).await;
    let came = hello(world.device, &world.key, &challenge, WINDOW);
    say(&mut window, came).await;
    assert_eq!(next(&mut window).await["type"], "welcome");
    let mut peek = call("carry.peek");
    peek["project"] = json!(other);
    assert_eq!(
        asked(&mut window, 1, peek).await["ok"]["project"],
        json!(other)
    );
}

#[tokio::test]
async fn a_guest_is_let_in_until_its_time_is_out_or_this_machine_expects_it_no_more() {
    let world = world().await;
    let work = project(&world, "Work").await;
    let host = world.paired.host_key();
    let now = banda_kernel::now_ms();

    // Its time runs out while it is in: the session ends, told why by
    // the machine's own word.
    let arc = key();
    let brief = world.paired.expect(&arc, world.owner, work, now + 400);
    let (mut socket, challenge) = knock(world.address, None).await;
    let came = hello(brief, &arc, &challenge, "");
    say(&mut socket, came.clone()).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
    assert_eq!(goodbye["reason"]["code"], "revoked");
    let words = goodbye["reason"]["message"].as_str().unwrap();
    assert!(words.contains("expects no Task"), "{words}");
    assert!(the_machine_s(host, &challenge, "", &came, &goodbye));

    // Past it, it gets no session.
    let (mut late, challenge) = knock(world.address, None).await;
    say(&mut late, hello(brief, &arc, &challenge, "")).await;
    let refused = next(&mut late).await;
    assert_eq!(refused["type"], "goodbye", "{refused}");
    assert_eq!(refused["reason"]["code"], "revoked");

    // Expected no more, as its move ended or the Person removed it, its
    // session ends at once, and its key opens no other.
    let devbox = key();
    let guest = (world.paired).expect(&devbox, world.owner, work, now + 60_000);
    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(guest, &devbox, &challenge, "")).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    world.paired.forget(guest);
    let goodbye = next(&mut socket).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
    assert!(
        goodbye["reason"]["message"]
            .as_str()
            .unwrap()
            .contains("expects no Task")
    );
    let (mut again, challenge) = knock(world.address, None).await;
    say(&mut again, hello(guest, &devbox, &challenge, "")).await;
    assert_eq!(next(&mut again).await["reason"]["code"], "forbidden");
}

/// #5168: a device an invitation let in hears it is paired once the roads
/// let it in by its key; the Person it brings is a member before that, so
/// nothing of theirs hangs on the wait.
#[tokio::test]
async fn a_device_let_in_hears_so_once_the_roads_let_it_in() {
    let world = world().await;
    let (ann, phone) = (PersonId::new(), key());
    world.paired.roads.send_replace(false);
    let member = NewMember {
        person: ann,
        role: banda_kernel::access::Role::Member,
        name: Some("Ann".into()),
        root: None,
    };
    let mut hears = std::pin::pin!(invited(&world, &phone, world.owner, Some(member)));
    let soon = tokio::time::timeout(Duration::from_millis(300), &mut hears);
    assert!(soon.await.is_err(), "not before the roads do");
    let listed = members(&world).await;
    let mut all = listed.as_array().unwrap().iter();
    assert!(all.any(|one| one["person"] == json!(ann)), "{listed}");
    world.paired.roads.send_replace(true);
    assert_eq!(hears.await.1["type"], "paired");
}

/// Removed, or kept no more, while it waits for the roads, a device never
/// hears it is paired.
#[tokio::test]
async fn a_device_that_went_as_it_was_let_in_is_not_told_it_is_paired() {
    for (kept, code) in [(true, "revoked"), (false, "busy")] {
        let world = world().await;
        let phone = key();
        world.paired.roads.send_replace(false);
        let mut hears = std::pin::pin!(invited(&world, &phone, world.owner, None));
        let soon = tokio::time::timeout(Duration::from_millis(300), &mut hears);
        assert!(soon.await.is_err(), "not before the roads do");
        let device = {
            let known = world.paired.known.lock().unwrap();
            let its = |one: &Device| one.key == public(&phone);
            *known.iter().find(|(_, one)| its(one)).unwrap().0
        };
        match kept {
            true => world.paired.remove(device),
            false => world.paired.forget(device),
        }
        world.paired.roads.send_replace(true);
        let said = hears.await.1;
        assert_eq!(said["type"], "goodbye", "{said}");
        assert_eq!(said["reason"]["code"], code, "{said}");
    }
}

/// The members as `world`'s owner lists them: each Person with their role.
async fn members(world: &World) -> Value {
    let owner = banda_kernel::Participant::Person(world.owner);
    (world
        .kernel
        .call(owner, "members.list", None, None, json!({})))
    .await
    .unwrap()
}

/// A device of `key` that asks at the door, let in as the engine lets in
/// one that holds an invitation of `by`: theirs, or, where it offers a
/// role, of `member`, the Person the engine made. Answers the device it
/// is, and the door's last word to it.
async fn invited(
    world: &World,
    key: &Ed25519KeyPair,
    by: PersonId,
    member: Option<NewMember>,
) -> (DeviceId, Value) {
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(
        &mut socket,
        ask(key, "Ann's phone", "phone", &challenge, BROWSER),
    )
    .await;
    let code = next(&mut socket).await["code"].as_str().unwrap().to_owned();
    let (_, answer) = world.paired.asked(&code);
    let person = member.as_ref().map_or(by, |member| member.person);
    let device = world.paired.pair(key, person, Some(BROWSER));
    let came = Came {
        device,
        by: Some(by),
        member,
    };
    answer.send(Ok(came)).unwrap();
    (device, next(&mut socket).await)
}

#[tokio::test]
async fn an_invitation_with_a_role_brings_a_member_whose_device_comes_in_while_they_are_one() {
    use banda_kernel::access::Role;
    let world = world().await;
    let ann = PersonId::new();
    let phone = key();
    let member = NewMember {
        person: ann,
        role: Role::Member,
        name: Some("Ann".into()),
        // Her own Banda's network brought her ID (#2771).
        root: Some("her network's root".into()),
    };
    let (device, paired) = invited(&world, &phone, world.owner, Some(member)).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    // Ann is a member before her device hears it is paired, as the admin
    // who invited her said in the machine's log.
    // She is listed by the name the invitation gave, with who brought her
    // and since when.
    let listed = members(&world).await;
    let list = listed.as_array().unwrap();
    let theirs = (list.iter().find(|one| one["person"] == json!(ann))).expect("Ann");
    assert_eq!(theirs["role"], "member", "{listed}");
    assert_eq!(theirs["name"], "Ann", "{listed}");
    assert_eq!(theirs["invited_by"], json!(world.owner), "{listed}");
    // The `at` the log gave her first fact, as after a restart (#2904).
    let owner = banda_kernel::Participant::Person(world.owner);
    let log = world
        .kernel
        .follow(owner, world.kernel.machine().unwrap())
        .await;
    let filter = banda_kernel::EventFilter {
        module: Some("members".into()),
        ..Default::default()
    };
    let facts = log.unwrap().events_after(0, filter, 100).await.unwrap();
    let first = facts
        .iter()
        .find(|fact| fact.payload["person"] == json!(ann));
    let first = first.expect("her fact");
    assert_eq!(theirs["since"], json!(first.at), "{listed}");
    // Her fact keeps the root, which no list shows.
    assert_eq!(first.payload["root"], "her network's root");
    assert!(theirs.get("root").is_none(), "{listed}");
    assert!(theirs.get("owner").is_none() && theirs.get("you").is_none());
    // The owner's entry says they are the owner, and the owner asked:
    // it is theirs. Nobody invited them, and no invitation named them.
    let owner = (list.iter().find(|one| one["owner"] == true)).expect("the owner");
    assert_eq!(owner["person"], json!(world.owner), "{listed}");
    assert_eq!(owner["you"], true, "{listed}");
    assert!(owner.get("invited_by").is_none() && owner.get("name").is_none());
    // What the caller may do is said on their row alone (#2869).
    let every = [
        "read",
        "write",
        "manage",
        "decide",
        "run",
        "trust",
        "administer",
    ];
    assert_eq!(owner["may"], json!(every), "{listed}");
    assert!(theirs.get("may").is_none(), "{listed}");

    // Her device comes in as Ann, and reads; the machine's own is an
    // admin's.
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    let came = hello(device, &phone, &challenge, BROWSER);
    say(&mut socket, came.clone()).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let call = |method: &str| json!({ "type": "call", "method": method });
    let seen = asked(&mut socket, 1, call("seen.device")).await;
    assert_eq!(seen["ok"]["participant"]["id"], json!(ann), "{seen}");
    let govern = asked(&mut socket, 2, call("seen.govern")).await;
    assert_eq!(govern["error"]["code"], "forbidden", "{govern}");
    assert_eq!(
        govern["error"]["message"],
        "Only the owner or an admin of this machine changes this."
    );
    // Her row says what she may do here: all but administer the machine,
    // which the window then does not offer her (#2869).
    let hers = asked(&mut socket, 3, call("members.list")).await;
    let hers = (hers["ok"].as_array().unwrap().iter()).find(|one| one["you"] == true);
    assert_eq!(
        hers.expect("her row")["may"],
        json!(&every[..6]),
        "{hers:?}"
    );

    // A member brings no member: the device her invitation would let in
    // is refused, and the members stay.
    let other = key();
    let brought = NewMember {
        person: PersonId::new(),
        role: Role::Viewer,
        name: Some("Bo".into()),
        root: None,
    };
    let (_, refused) = invited(&world, &other, ann, Some(brought)).await;
    assert_eq!(refused["type"], "goodbye", "{refused}");
    assert_eq!(refused["reason"]["code"], "forbidden", "{refused}");
    assert_eq!(members(&world).await.as_array().unwrap().len(), 2);

    // Taken out, her session ends at once, and what it heard with it: the
    // machine says so itself, though its port here let go of no device.
    // What she hears may say its own refusal first.
    // She comes in no more.
    let road =
        json!({ "type": "stream", "method": "window.requests", "params": { "can": ["act"] } });
    let held = asked(&mut socket, 4, road).await;
    assert_eq!(held["ok"]["stream"], 4, "{held}");
    let work = project(&world, "Work").await;
    // A call that runs is answered still, after the goodbye too: the one
    // that ends a session may be its own. Frames are read in order, so it
    // runs once the next is answered.
    let mut late = call("seen.late");
    late["id"] = json!(6);
    say(&mut socket, late).await;
    let follow = json!({ "type": "subscribe", "project": work, "after": 0 });
    let followed = asked(&mut socket, 5, follow).await;
    assert_eq!(followed["ok"]["subscription"], 5, "{followed}");
    take_out(&world, ann).await;
    let goodbye = loop {
        let heard = next(&mut socket).await;
        let refused = heard["error"]["code"] == "forbidden";
        if heard["type"] != "event" && !refused {
            break heard;
        }
    };
    assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    let host = world.paired.host_key();
    assert!(the_machine_s(host, &challenge, BROWSER, &came, &goodbye));
    let late = next(&mut socket).await;
    assert_eq!(late["id"], 6, "{late}");
    ends(&mut socket).await;
    let (mut again, challenge) = knock(world.address, Some(BROWSER)).await;
    say(&mut again, hello(device, &phone, &challenge, BROWSER)).await;
    let goodbye = next(&mut again).await;
    assert_eq!(goodbye["reason"]["code"], "forbidden", "{goodbye}");
    let words = goodbye["reason"]["message"].as_str().unwrap();
    assert!(words.contains("no member of this machine"), "{words}");

    // Her ID stays her network's: another's brings no one in by it, in
    // words that say nothing of her, and her own brings her back (#2771).
    let by_root = |root: Option<&str>| NewMember {
        person: ann,
        role: Role::Member,
        name: Some("Ann".into()),
        root: root.map(str::to_owned),
    };
    for root in [Some("another network's root"), None] {
        let (_, refused) = invited(&world, &key(), world.owner, Some(by_root(root))).await;
        assert_eq!(refused["reason"]["code"], "forbidden", "{refused}");
        assert!(!refused.to_string().contains("member"), "{refused}");
    }
    let (_, paired) = invited(
        &world,
        &key(),
        world.owner,
        Some(by_root(Some("her network's root"))),
    )
    .await;
    assert_eq!(paired["type"], "paired", "{paired}");
}

/// #3418: an invitation a member made for a device of their own is held to
/// what they may do as the device comes, not as they made it.
#[tokio::test]
async fn a_member_made_a_viewer_brings_in_no_device_by_an_invitation_made_before() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, _socket) = member(&world, "Ann", Role::Member).await;
    for (now, said) in [
        ("member", "paired"),
        ("viewer", "goodbye"),
        ("admin", "paired"),
    ] {
        role(&world, ann, now).await;
        let (device, answer) = invited(&world, &key(), ann, None).await;
        assert_eq!(answer["type"], said, "{now}: {answer}");
        let kept = world.paired.device(device).is_some();
        assert_eq!(kept, said == "paired", "{now}: one not let in is let go of");
    }
    take_out(&world, ann).await;
    let (device, refused) = invited(&world, &key(), ann, None).await;
    assert_eq!(refused["reason"]["code"], "forbidden", "{refused}");
    assert!(world.paired.device(device).is_none());
}

/// #5175: a Person who set their Banda up anew has their ID and another
/// root. An admin frees the ID once they are out, and the next who comes in
/// by it binds theirs, for good again.
#[tokio::test]
async fn an_id_an_admin_freed_binds_the_next_root_and_no_member_s_or_the_owner_s_is_freed() {
    use banda_kernel::access::Role;
    let world = world().await;
    let ann = PersonId::new();
    let by_root = |root: &str| NewMember {
        person: ann,
        role: Role::Member,
        name: Some("Ann".into()),
        root: Some(root.into()),
    };
    let frees = async |by: PersonId, person: PersonId| {
        let command = Some(banda_kernel::CommandId::new());
        let params = json!({ "person": person });
        let by = banda_kernel::Participant::Person(by);
        (world.kernel.call(by, "members.free", None, command, params)).await
    };
    let known = async |person: PersonId| {
        let owner = banda_kernel::Participant::Person(world.owner);
        let params = json!({ "person": person });
        (world
            .kernel
            .call(owner, "members.known", None, None, params))
        .await
    };
    let code = |refused: Result<Value, banda_kernel::Refusal>| refused.unwrap_err().code;
    use banda_kernel::Code;

    assert_eq!(code(known(ann).await), Code::NotFound);
    assert_eq!(code(frees(world.owner, ann).await), Code::NotFound);
    let (_, paired) = invited(&world, &key(), world.owner, Some(by_root("her first"))).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    assert_eq!(
        known(ann).await.unwrap(),
        json!({ "name": "Ann", "member": true })
    );
    assert_eq!(known(world.owner).await.unwrap()["owner"], true);
    // A member's now, the owner's, and by one who is no admin.
    assert_eq!(code(frees(world.owner, ann).await), Code::Conflict);
    assert_eq!(code(frees(world.owner, world.owner).await), Code::Forbidden);
    assert_eq!(code(frees(ann, ann).await), Code::Forbidden);

    take_out(&world, ann).await;
    assert_eq!(known(ann).await.unwrap(), json!({ "name": "Ann" }));
    let (_, refused) = invited(&world, &key(), world.owner, Some(by_root("her second"))).await;
    assert_eq!(refused["reason"]["code"], "forbidden", "{refused}");
    // Freed twice as once.
    for _ in 0..2 {
        frees(world.owner, ann).await.unwrap();
    }
    let (_, paired) = invited(&world, &key(), world.owner, Some(by_root("her second"))).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    take_out(&world, ann).await;
    let (_, refused) = invited(&world, &key(), world.owner, Some(by_root("her first"))).await;
    assert_eq!(refused["reason"]["code"], "forbidden", "{refused}");
}

#[tokio::test]
async fn a_member_made_a_viewer_hears_no_more_what_a_viewer_may_not_open() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, mut socket) = member(&world, "Ann", Role::Member).await;
    // How many pieces stream `id` said among `heard`, which is nothing else.
    let pieces = |heard: &[Value], id: u64| {
        assert!(heard.iter().all(|one| one["type"] == "piece"), "{heard:?}");
        heard.iter().filter(|one| one["stream"] == id).count()
    };
    let answered = async |socket: &mut Socket, id: u64| {
        let heard = heard_until(socket, |frame| frame["id"] == id).await;
        heard.last().unwrap().clone()
    };
    let opened = ["seen.looks", "seen.runs", "window.requests"];
    for (id, method) in (1..).zip(opened) {
        let params = json!({ "can": ["act"] });
        let open = json!({ "type": "stream", "id": id, "method": method, "params": params });
        say(&mut socket, open).await;
        let held = answered(&mut socket, id).await;
        assert_eq!(held["ok"]["stream"], id, "{held}");
    }
    // Still a member, she hears them all.
    role(&world, ann, "member").await;
    let heard = heard_by_now(&mut socket, 5).await;
    assert!((1..3).all(|id| pieces(&heard, id) > 1), "{heard:?}");

    // A viewer, she hears why what needs more ends, each once, and no
    // piece of it after. What a viewer reads is heard still, and her
    // session goes on.
    role(&world, ann, "viewer").await;
    let mut lost = std::collections::BTreeSet::new();
    let by = std::time::Instant::now() + Duration::from_secs(5);
    while lost.len() < 2 {
        assert!(std::time::Instant::now() < by, "only {lost:?} ended");
        let frame = next(&mut socket).await;
        if frame["type"] == "piece" {
            let of = frame["stream"].as_u64().unwrap();
            assert!(!lost.contains(&of), "{frame}");
            continue;
        }
        assert_eq!(frame["error"]["code"], "forbidden", "{frame}");
        assert_eq!(
            frame["error"]["message"],
            "A viewer of this machine reads, and changes nothing."
        );
        lost.insert(frame["id"].as_u64().unwrap());
    }
    assert_eq!(lost, [2, 3].into());
    let heard = heard_by_now(&mut socket, 6).await;
    assert!(pieces(&heard, 1) > 1, "{heard:?}");
    assert_eq!(pieces(&heard, 2), 0, "{heard:?}");

    // Made a member again, she opens it anew, by the same id too.
    role(&world, ann, "member").await;
    say(&mut socket, runs(2, false, json!({}))).await;
    let again = answered(&mut socket, 2).await;
    assert_eq!(again["ok"]["stream"], 2, "{again}");
}

/// The machine's log is every Person's and every Project's: one who only
/// reads is told of it what the module of each fact gives readers.
#[tokio::test]
async fn one_who_only_reads_is_told_of_the_machines_log_what_its_modules_give_readers() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, mut socket) = member(&world, "Ann", Role::Member).await;
    let call = json!({ "type": "call", "method": "seen.device" });
    let hers = asked(&mut socket, 1, call).await["ok"]["device"].clone();
    let machine = world.kernel.machine().unwrap();
    // One fact readers are given, one no one's, the owner's and hers.
    let says = async || {
        let none = Value::Null;
        for (kind, device) in [
            ("open", &none),
            ("shut", &none),
            ("shut", &json!(world.device)),
            ("shut", &hers),
        ] {
            commanded(
                &world,
                "seen.say",
                json!({ "kind": kind, "device": device }),
            )
            .await;
        }
        project(&world, "Work").await;
    };
    // What `heard` says of the log, each fact by its module and kind, and
    // whether it names her device.
    let facts = |heard: &[Value]| -> Vec<String> {
        let events = heard.iter().filter(|frame| frame["type"] == "event");
        let named = events.map(|frame| {
            let event = &frame["event"];
            let own = event["payload"]["device"] == hers;
            let of = if own { " hers" } else { "" };
            format!(
                "{}.{}{of}",
                event["module"].as_str().unwrap(),
                event["kind"].as_str().unwrap()
            )
        });
        named.collect()
    };
    let follow = |id: u64, after: i64| json!({ "type": "subscribe", "id": id, "project": machine, "after": after });
    let given = ["seen.open", "seen.shut hers", "projects.changed"];

    // A member is told all of it.
    say(&mut socket, follow(2, 0)).await;
    for kind in ["open", "shut"] {
        commanded(&world, "seen.say", json!({ "kind": kind })).await;
    }
    let heard = facts(&heard_by_now(&mut socket, 3).await);
    assert!(
        heard.ends_with(&["seen.open".into(), "seen.shut".into()]),
        "{heard:?}"
    );

    // Lowered as she follows it, she is told what readers are, and her
    // session goes on.
    role(&world, ann, "viewer").await;
    heard_by_now(&mut socket, 4).await;
    says().await;
    let heard = facts(&heard_by_now(&mut socket, 5).await);
    assert_eq!(heard, given, "live");

    // So is she of what the log holds from before.
    let stop = json!({ "type": "unsubscribe", "subscription": 2 });
    asked(&mut socket, 6, stop).await;
    say(&mut socket, follow(7, 0)).await;
    let heard = facts(&heard_by_now(&mut socket, 8).await);
    assert!(heard.ends_with(&given.map(String::from)), "{heard:?}");
    let others = |fact: &String| fact == "seen.shut" || fact.starts_with("members.");
    assert!(!heard.iter().any(others), "{heard:?}");

    // A member again, she is told all of it from there on.
    role(&world, ann, "member").await;
    commanded(&world, "seen.say", json!({ "kind": "shut" })).await;
    let heard = facts(&heard_by_now(&mut socket, 9).await);
    assert!(heard.ends_with(&["seen.shut".into()]), "{heard:?}");
}

/// A fact that names a Person in the field its module's manifest says is
/// told them alone: to no one else, the machine's owner neither, from
/// before they followed or as it comes; one that names none, or of a kind
/// the manifest leaves open, is told all.
#[tokio::test]
async fn a_persons_own_facts_are_told_to_them_alone() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, mut hers) = member(&world, "Ann", Role::Member).await;
    let (_, mut his) = member(&world, "Bob", Role::Admin).await;
    let (mut owners, challenge) = knock(world.address, Some(WINDOW)).await;
    let own = hello(world.device, &world.key, &challenge, WINDOW);
    say(&mut owners, own).await;
    assert_eq!(next(&mut owners).await["type"], "welcome");

    let says = async || {
        for (kind, person) in [
            ("shut", Value::Null),
            ("shut", json!(world.owner)),
            ("shut", json!(ann)),
            ("shut", json!("no one's")),
            ("cue", json!(world.owner)),
        ] {
            let params = json!({ "kind": kind, "person": person });
            commanded(&world, "seen.say", params).await;
        }
    };
    let machine = world.kernel.machine().unwrap();
    let told = |heard: &[Value]| -> Vec<(String, Value)> {
        let events = heard.iter().filter(|frame| frame["type"] == "event");
        let events = events.map(|frame| &frame["event"]);
        let said = events.filter(|event| event["module"] == "seen");
        said.map(|event| {
            let kind = event["kind"].as_str().unwrap().to_owned();
            (kind, event["payload"]["person"].clone())
        })
        .collect()
    };
    let all = ("shut".to_owned(), Value::Null);
    let cue = ("cue".to_owned(), json!(world.owner));
    let told_to = |own: &[PersonId]| {
        let own = own.iter().map(|person| ("shut".to_owned(), json!(person)));
        let (first, last) = ([all.clone()], [cue.clone()]);
        first.into_iter().chain(own).chain(last).collect::<Vec<_>>()
    };
    let mut followers = [
        (&mut owners, told_to(&[world.owner])),
        (&mut hers, told_to(&[ann])),
        (&mut his, told_to(&[])),
    ];
    says().await;
    for (socket, theirs) in &mut followers {
        let follow = json!({ "type": "subscribe", "id": 2, "project": machine, "after": 0 });
        say(socket, follow).await;
        let heard = told(&heard_by_now(socket, 3).await);
        assert_eq!(&heard, theirs);
    }
    says().await;
    for (socket, theirs) in &mut followers {
        let heard = told(&heard_by_now(socket, 4).await);
        assert_eq!(&heard, theirs);
    }
}

/// Opens a session of `name`, a member of `world` by `role`.
async fn member(world: &World, name: &str, role: banda_kernel::access::Role) -> (PersonId, Socket) {
    let (person, phone) = (PersonId::new(), key());
    let member = NewMember {
        person,
        role,
        name: Some(name.into()),
        root: None,
    };
    let (device, _) = invited(world, &phone, world.owner, Some(member)).await;
    let (mut socket, challenge) = knock(world.address, Some(BROWSER)).await;
    say(&mut socket, hello(device, &phone, &challenge, BROWSER)).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    (person, socket)
}

/// Gives the member `person` the role `role`, as `world`'s owner does.
async fn role(world: &World, person: PersonId, role: &str) {
    let params = json!({ "person": person, "role": role });
    commanded(world, "members.role", params).await;
}

/// What asks for `seen.runs` as stream `id`, to be kept where `again`.
fn runs(id: u64, again: bool, params: Value) -> Value {
    json!({ "type": "stream", "id": id, "method": "seen.runs", "params": params, "again": again })
}

/// The frames `socket` hears until `done` says so of one, that one last.
async fn heard_until(socket: &mut Socket, done: impl Fn(&Value) -> bool) -> Vec<Value> {
    let mut heard = Vec::new();
    let hears = async {
        loop {
            heard.push(next(socket).await);
            if done(heard.last().unwrap()) {
                break;
            }
        }
    };
    let ended = tokio::time::timeout(Duration::from_secs(5), hears).await;
    assert!(ended.is_ok(), "it never came: {heard:?}");
    heard
}

/// What a session hears before a call it makes now is answered.
async fn heard_by_now(socket: &mut Socket, call: u64) -> Vec<Value> {
    let late = json!({ "type": "call", "id": call, "method": "seen.late" });
    say(socket, late).await;
    let mut heard = heard_until(socket, |frame| frame["id"] == call).await;
    assert!(heard.pop().unwrap()["ok"].is_object());
    heard
}

#[tokio::test]
async fn a_stream_a_role_refused_is_heard_once_it_is_raised_and_only_by_who_asked_so() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, mut hers) = member(&world, "Ann", Role::Viewer).await;
    let (_, mut his) = member(&world, "Bob", Role::Member).await;
    let opened = asked(&mut his, 1, runs(1, true, json!({ "mark": "his" }))).await;
    assert_eq!(opened["ok"]["stream"], 1);

    // Kept, as she asked; not, as one that asks it not; let go; and kept,
    // and gone by then.
    for (id, again, params) in [
        (1, true, json!({ "mark": "hers" })),
        (2, false, json!({ "mark": "unmarked" })),
        (3, true, json!({ "mark": "let go" })),
        (4, true, json!({ "gone": true })),
    ] {
        let refused = asked(&mut hers, id, runs(id, again, params)).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
    }
    let stop = json!({ "type": "unsubscribe", "subscription": 3 });
    asked(&mut hers, 5, stop).await;

    // The members change and her role does not: nothing is said.
    let (_, _cat) = member(&world, "Cat", Role::Viewer).await;
    assert_eq!(heard_by_now(&mut hers, 6).await, [] as [Value; 0]);

    // Raised, she hears the one she kept, its answer before its pieces, and
    // why the other is not there; nothing of the rest.
    role(&world, ann, "member").await;
    let heard = heard_by_now(&mut hers, 7).await;
    let (pieces, answers): (Vec<_>, Vec<_>) =
        (heard.iter()).partition(|frame| frame["type"] == "piece");
    assert!(pieces.len() > 1, "{heard:?}");
    assert!(pieces.iter().all(|piece| piece["stream"] == 1), "{heard:?}");
    let answer = |id: u64| answers.iter().find(|frame| frame["id"] == id).unwrap();
    assert_eq!(answers.len(), 2, "{heard:?}");
    assert_eq!(answer(1)["ok"]["stream"], 1, "{heard:?}");
    assert_eq!(answer(4)["error"]["code"], "not_found");
    let first = (heard.iter()).find(|frame| frame["id"] == 1 || frame["stream"] == 1);
    assert_eq!(first.unwrap()["type"], "result", "{heard:?}");
    assert_eq!(["hers", "unmarked", "let go"].map(marked), [1, 0, 0]);

    // His went on all along, opened once.
    let heard = heard_by_now(&mut his, 2).await;
    assert!(heard.len() > 1);
    assert!(heard.iter().all(|frame| frame["type"] == "piece"));
    assert_eq!(marked("his"), 1);
}

#[tokio::test]
async fn a_role_that_rises_and_falls_again_and_again_leaves_a_stream_as_the_last_one_says() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, mut socket) = member(&world, "Ann", Role::Viewer).await;
    let asks = async |socket: &mut Socket| asked(socket, 1, runs(1, true, json!({}))).await;
    let refused = |frame: &Value| frame["error"]["code"] == "forbidden";
    let opened = |frame: &Value| frame["ok"]["stream"] == 1;
    assert!(refused(&asks(&mut socket).await));

    // Raised twice: cut between the two, it is asked again, as the client
    // asks it, and kept again.
    for _ in 0..2 {
        role(&world, ann, "member").await;
        heard_until(&mut socket, opened).await;
        heard_until(&mut socket, |frame| frame["type"] == "piece").await;
        role(&world, ann, "viewer").await;
        heard_until(&mut socket, refused).await;
        assert!(refused(&asks(&mut socket).await));
    }

    // Raised and lowered with no time to hear it between: it may have
    // opened and been cut, and is then asked again, or never opened.
    for _ in 0..10 {
        role(&world, ann, "member").await;
        role(&world, ann, "viewer").await;
    }
    let mut call = 10;
    let mut settles = async |socket: &mut Socket| loop {
        let heard = heard_by_now(socket, call).await;
        call += 1;
        let cut = heard.iter().skip_while(|frame| !opened(frame)).any(refused);
        let pieces = heard.iter().any(|frame| frame["type"] == "piece");
        if !cut {
            return pieces;
        }
        assert!(refused(&asks(socket).await));
    };
    assert!(!settles(&mut socket).await, "a viewer hears a piece");
    role(&world, ann, "member").await;
    assert!(settles(&mut socket).await, "a member hears none");
}

#[tokio::test]
async fn the_streams_a_session_keeps_are_bounded_and_go_with_it() {
    use banda_kernel::access::Role;
    let world = world().await;
    let (ann, mut socket) = member(&world, "Ann", Role::Viewer).await;
    let mark = json!({ "mark": "goes with it" });
    const MOST: u64 = 2_048;
    let code = async |id: u64, socket: &mut Socket| {
        let refused = asked(socket, id, runs(id, true, mark.clone())).await;
        refused["error"]["code"].clone()
    };
    for id in 1..=MOST {
        assert_eq!(code(id, &mut socket).await, "forbidden");
    }
    assert_eq!(code(MOST + 1, &mut socket).await, "busy");
    // One let go makes room for another, and one kept is asked again.
    let stop = json!({ "type": "unsubscribe", "subscription": 1 });
    asked(&mut socket, 0, stop).await;
    for id in [MOST + 1, 2] {
        assert_eq!(code(id, &mut socket).await, "forbidden");
    }

    // The session over, a role raised opens none of them.
    socket.close(None).await.unwrap();
    while let Some(Ok(_)) = socket.next().await {}
    tokio::time::sleep(Duration::from_millis(200)).await;
    role(&world, ann, "member").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(marked("goes with it"), 0);
}

/// Takes the member `person` out, as `world`'s owner does.
async fn take_out(world: &World, person: PersonId) {
    commanded(world, "members.remove", json!({ "person": person })).await;
}

#[tokio::test]
async fn a_machine_a_member_expected_is_expected_no_more_once_they_are_taken_out() {
    use banda_kernel::access::Role;
    let world = world().await;
    let work = project(&world, "Work").await;
    let (ann, bo) = (PersonId::new(), PersonId::new());
    for (person, name) in [(ann, "Ann"), (bo, "Bo")] {
        let member = NewMember {
            person,
            role: Role::Member,
            name: Some(name.into()),
            root: None,
        };
        assert_eq!(
            invited(&world, &key(), world.owner, Some(member)).await.1["type"],
            "paired"
        );
    }
    let until = banda_kernel::now_ms() + 60_000;
    let come = async |machine: &Ed25519KeyPair, guest| {
        let (mut socket, challenge) = knock(world.address, None).await;
        say(&mut socket, hello(guest, machine, &challenge, "")).await;
        let first = next(&mut socket).await;
        (socket, first)
    };
    let (hers, his) = (key(), key());
    let of_ann = world.paired.expect(&hers, ann, work, until);
    let of_bo = world.paired.expect(&his, bo, work, until);
    let (mut anns, welcome) = come(&hers, of_ann).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    let (mut bos, welcome) = come(&his, of_bo).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // Two expect one machine, the later one's record kept: each session
    // is its own Person's.
    let shared = key();
    let of_both = world.paired.expect(&shared, ann, work, until);
    let (mut ann_shared, welcome) = come(&shared, of_both).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    (world.paired.known.lock().unwrap())
        .get_mut(&of_both)
        .unwrap()
        .person = bo;
    let (mut bo_shared, welcome) = come(&shared, of_both).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // Its session ends with her, before its time is out, and it comes in
    // no more; another member's stays.
    take_out(&world, ann).await;
    let hers = come(&hers, of_ann).await.1;
    for goodbye in [next(&mut anns).await, hers, next(&mut ann_shared).await] {
        assert_eq!(goodbye["type"], "goodbye", "{goodbye}");
        assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
        let words = goodbye["reason"]["message"].as_str().unwrap();
        assert!(words.contains("expects no Task"), "{words}");
    }
    let leave = json!({ "type": "call", "method": "seen.leave" });
    for his in [&mut bos, &mut bo_shared] {
        let left = asked(his, 1, leave.clone()).await;
        assert_eq!(left["ok"]["participant"]["id"], json!(bo), "{left}");
    }
}

#[tokio::test]
async fn a_machine_expected_for_a_move_stands_as_a_member_at_most_and_one_of_the_network_as_the_owner()
 {
    let world = world().await;
    let (work, nowhere) = (
        project(&world, "Work").await,
        project(&world, "Nowhere").await,
    );
    let call = |method: &str| json!({ "type": "call", "method": method });

    // Expected by the owner, an admin: it stands as them, and no higher
    // than a member.
    let arc = key();
    let until = banda_kernel::now_ms() + 60_000;
    let guest = world.paired.expect(&arc, world.owner, work, until);
    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(guest, &arc, &challenge, "")).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let left = asked(&mut socket, 1, call("seen.leave")).await;
    assert_eq!(left["ok"]["participant"]["id"], json!(world.owner));
    let govern = asked(&mut socket, 2, call("seen.govern")).await;
    assert_eq!(govern["error"]["code"], "forbidden", "{govern}");
    let words = govern["error"]["message"].as_str().unwrap();
    assert!(words.contains("a member at most"), "{words}");
    // Nor by a method that asks for more as it runs.
    let raise = asked(&mut socket, 3, call("seen.raise")).await;
    assert_eq!(raise["error"]["code"], "forbidden", "{raise}");
    let words = raise["error"]["message"].as_str().unwrap();
    assert!(words.contains("a member at most"), "{words}");
    // Nor in another Project a method it reaches delivers into.
    let hand = |at: &str, to: ProjectId| {
        let mut hand = call("carry.hand");
        hand["project"] = json!(work);
        hand["params"] = json!({ "to": to, "at": at });
        hand
    };
    let seized = asked(&mut socket, 4, hand("seize", nowhere)).await;
    assert_eq!(seized["error"]["code"], "forbidden", "{seized}");
    let words = seized["error"]["message"].as_str().unwrap();
    assert!(words.contains("a member at most"), "{words}");
    let lifted = asked(&mut socket, 5, hand("lift", nowhere)).await;
    assert_eq!(lifted["ok"]["read"], 0, "{lifted}");

    // A machine of the network, come to share the log, is the owner's.
    let devbox = key();
    let machine = world.paired.meet(&devbox, world.owner, nowhere);
    let (mut socket, challenge) = knock(world.address, None).await;
    say(&mut socket, hello(machine, &devbox, &challenge, "")).await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let govern = asked(&mut socket, 1, call("seen.govern")).await;
    assert_eq!(govern["ok"]["device"], json!(machine), "{govern}");
    let raise = asked(&mut socket, 2, call("seen.raise")).await;
    assert_eq!(raise["ok"]["device"], json!(machine), "{raise}");
    let hand = |at: &str| {
        let mut hand = call("carry.hand");
        hand["project"] = json!(nowhere);
        hand["params"] = json!({ "to": work, "at": at });
        hand
    };
    let seized = asked(&mut socket, 3, hand("seize")).await;
    assert!(seized["ok"].is_object(), "{seized}");
    let lifted = asked(&mut socket, 4, hand("lift")).await;
    assert_eq!(lifted["ok"]["read"], 1, "{lifted}");
}

/// A device's session holds the road to its window (ADR 0029, decision
/// 2, as amended 2026-12-14), and its touch is a hint kept in memory
/// alone: two touches write no fact, as one writes none, so a touch sent
/// again changes nothing (`acting-without-receipt`). A session that
/// holds no road is refused one, in words.
#[tokio::test]
async fn a_device_s_touch_marks_its_own_road_in_memory_and_writes_no_fact() {
    let world = world().await;
    let came_in = async || {
        let (mut socket, challenge) = knock(world.address, Some(WINDOW)).await;
        say(
            &mut socket,
            hello(world.device, &world.key, &challenge, WINDOW),
        )
        .await;
        assert_eq!(next(&mut socket).await["type"], "welcome");
        socket
    };
    let mut holding = came_in().await;
    let road =
        json!({ "type": "stream", "method": "window.requests", "params": { "can": ["act"] } });
    let held = asked(&mut holding, 1, road).await;
    assert_eq!(held["ok"]["stream"], 1, "{held}");

    let owner = banda_kernel::Participant::Person(world.owner);
    let machine = world.kernel.machine().unwrap();
    let log = world.kernel.follow(owner, machine).await.unwrap();
    let facts = async || {
        log.events_after(0, Default::default(), 10_000)
            .await
            .unwrap()
            .len()
    };
    let before = facts().await;
    let touch = json!({ "type": "call", "method": "window.touched" });
    for id in [2, 3] {
        let touched = asked(&mut holding, id, touch.clone()).await;
        assert!(touched.get("error").is_none(), "{touched}");
    }
    assert_eq!(facts().await, before, "a touch writes no fact");

    let mut other = came_in().await;
    let refused = asked(&mut other, 1, touch).await;
    assert_eq!(refused["error"]["code"], "conflict", "{refused}");
    let words = refused["error"]["message"].as_str().unwrap();
    assert!(words.contains("holds no road"), "{words}");
}

/// The next text frame a socket over any stream hears, as `next` does
/// over TCP.
async fn heard<S>(socket: &mut tokio_tungstenite::WebSocketStream<S>) -> Value
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), socket.next()).await;
        match message.expect("a frame in time") {
            Some(Ok(Message::Text(text))) => return serde_json::from_str(&text).unwrap(),
            Some(Ok(_)) => {}
            closed => panic!("closed: {closed:?}"),
        }
    }
}

/// Whether `frame` is the door's `busy`, in words one acts on.
fn busy(frame: &Value) -> bool {
    frame["type"] == "goodbye"
        && frame["reason"]["code"] == "busy"
        && (frame["reason"]["message"].as_str())
            .is_some_and(|said| said.contains("try again in a moment"))
}

/// A connection `knock` opens that the door lets in, once a place is free
/// again: its socket and challenge.
async fn let_in<S>(
    knock: impl AsyncFn() -> (tokio_tungstenite::WebSocketStream<S>, Value),
) -> (tokio_tungstenite::WebSocketStream<S>, Value) {
    for _ in 0..100 {
        let (socket, first) = knock().await;
        if first["type"] == "challenge" {
            return (socket, first);
        }
        assert!(busy(&first), "{first}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no place came back");
}

/// #3376, #3190: the door holds 128 sessions at most that proved no key
/// yet, of those that come to its port. One more is told `busy`, and a place comes back
/// however a session leaves it: hung up, or welcomed.
#[tokio::test]
async fn the_door_holds_few_unproved_sessions_and_a_place_comes_back_however_one_ends() {
    let world = world().await;
    let mut waiting = Vec::new();
    for _ in 0..128 {
        waiting.push(knock(world.address, Some(WINDOW)).await);
    }
    let (_, more) = knocked(world.address, Some(WINDOW)).await;
    assert!(busy(&more), "{more}");

    // One that hangs up gives its place back.
    drop(waiting.pop());
    let (mut asking, challenge) = let_in(async || knocked(world.address, Some(WINDOW)).await).await;
    // So does one that asks to be paired: it waits in the engine's asking,
    // bounded there, and holds no place a device that proves its key needs.
    say(
        &mut asking,
        ask(&key(), "a phone", "phone", &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut asking).await["type"], "asked");
    let (mut socket, challenge) = let_in(async || knocked(world.address, Some(WINDOW)).await).await;
    let (_, more) = knocked(world.address, Some(WINDOW)).await;
    assert!(busy(&more), "full again: {more}");

    // So does one welcomed, which is a session now and no longer waits.
    say(
        &mut socket,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    let said = next(&mut socket).await;
    assert_eq!(said["type"], "welcome", "{said}");
    let_in(async || knocked(world.address, Some(WINDOW)).await).await;
}

/// Whose key brought a pipe, as its road says: none is a stranger's.
type Brought = ([u8; 32], Option<PersonId>);
type ToDoor = tokio::sync::mpsc::Sender<(Box<dyn devices::Pipe>, Option<Brought>)>;

/// The door of `world` on the pipes a road hands it.
fn piped_door(world: &World) -> ToDoor {
    let (to_door, pipes) = devices::pipes();
    let door = devices::router(world.kernel.clone(), world.paired.clone(), "test");
    let door = door.into_make_service_with_connect_info::<devices::Knock>();
    tokio::spawn(async move { axum::serve(pipes, door).await });
    to_door
}

type Piped = tokio_tungstenite::WebSocketStream<tokio::io::DuplexStream>;

/// A pipe `brought` hands `to_door`, which carries on `most` bytes no one
/// has read yet.
async fn knocks(to_door: &ToDoor, brought: Option<Brought>, most: usize) -> Piped {
    let (ours, theirs) = tokio::io::duplex(most);
    to_door.send((Box::new(theirs), brought)).await.unwrap();
    let mut request = "ws://door/ws".into_client_request().unwrap();
    (request.headers_mut()).insert("origin", WINDOW.parse().unwrap());
    tokio_tungstenite::client_async(request, ours)
        .await
        .unwrap()
        .0
}

/// A pipe `brought` hands `to_door`, and the first word it hears there.
async fn came(to_door: &ToDoor, brought: Option<Brought>) -> (Piped, Value) {
    let mut socket = knocks(to_door, brought, 64 << 10).await;
    let first = heard(&mut socket).await;
    (socket, first)
}

/// #3376: a stranger the road names holds 2 unproved sessions at most,
/// and pairs at that bound; its third is told `busy`, while a member of
/// the Person's network comes in beside it, as another stranger does.
#[tokio::test]
async fn a_stranger_holds_two_unproved_sessions_at_most() {
    let world = world().await;
    let to_door = piped_door(&world);
    let stranger = async |key: u8| came(&to_door, Some(([key; 32], None))).await;
    let said = async |socket: &mut tokio_tungstenite::WebSocketStream<_>, frame: Value| {
        use futures::SinkExt;
        socket.send(Message::text(frame.to_string())).await.unwrap();
        heard(socket).await
    };
    let one = stranger(1).await;
    assert_eq!(one.1["type"], "challenge");
    // Each held open while the next comes.
    let (mut two, asked_by) = stranger(1).await;
    assert_eq!(asked_by["type"], "challenge");
    let (_, three) = stranger(1).await;
    assert!(busy(&three), "{three}");
    assert_eq!(stranger(2).await.1["type"], "challenge");

    // A member's device, which its road brought by a key it paired, comes
    // in: no stranger holds its place.
    let (mut member, challenge) = came(&to_door, Some(([3; 32], Some(world.owner)))).await;
    let welcome = said(
        &mut member,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");

    // And the stranger pairs at its bound: it asks, and waits for the Person.
    let asks = ask(&key(), "a phone", "phone", &asked_by, WINDOW);
    assert_eq!(said(&mut two, asks).await["type"], "asked");

    // Its place comes back as one of its own hangs up.
    drop(one);
    let_in(async || stranger(1).await).await;
}

/// #3376: each Person's devices have places of their own for sessions that
/// prove no key yet, 256 by all their keys: a member who fills theirs keeps
/// out no other Person, no stranger, and none whose road names no key.
#[tokio::test]
async fn one_who_fills_their_unproved_places_keeps_out_no_one_else() {
    let world = world().await;
    let to_door = piped_door(&world);
    let (ann, bob, owner) = (PersonId::new(), PersonId::new(), PersonId::new());
    let theirs = async |key: u8| came(&to_door, Some(([key; 32], Some(ann)))).await;
    let mut held = Vec::new();
    // One key holds half of them, so another device of theirs comes in.
    for key in [1, 2] {
        for n in 0..128 {
            let (socket, first) = theirs(key).await;
            assert_eq!(first["type"], "challenge", "{key}, {n}: {first}");
            held.push(socket);
        }
        let (_, one_more) = theirs(key).await;
        assert!(busy(&one_more), "{one_more}");
    }
    let (_, one_more) = theirs(9).await;
    assert!(busy(&one_more), "{one_more}");
    for other in [
        Some(([10; 32], Some(owner))),
        Some(([11; 32], Some(bob))),
        Some(([12; 32], None)),
        None,
    ] {
        let (_, first) = came(&to_door, other).await;
        assert_eq!(first["type"], "challenge", "{other:?}: {first}");
    }
    drop(held.pop());
    let_in(async || theirs(9).await).await;
}

/// #3376: a session whose client reads nothing the door says gives its
/// place back in the time a `hello` has: at the challenge, and at the
/// `goodbye` its first frame got it.
#[tokio::test]
async fn a_session_that_reads_nothing_gives_its_unproved_place_back() {
    use futures::SinkExt;
    let world = world().await;
    let to_door = piped_door(&world);
    let stranger = Some(([1; 32], None));
    let narrow = async || knocks(&to_door, stranger, 64).await;
    let _mute = narrow().await;
    let mut refused = narrow().await;
    assert_eq!(heard(&mut refused).await["type"], "challenge");
    refused.send(Message::text("no hello")).await.unwrap();
    let (_, third) = came(&to_door, stranger).await;
    assert!(busy(&third), "{third}");
    tokio::time::sleep(Duration::from_secs(10)).await;
    let one = let_in(async || came(&to_door, stranger).await).await;
    let two = let_in(async || came(&to_door, stranger).await).await;
    drop((one, two));
}

/// #5168: a device let in as its client went, before it heard it was
/// asking, is in: the Person it brings is a member, as it comes back by its
/// key.
#[tokio::test]
async fn one_let_in_as_they_went_unheard_is_a_member() {
    use futures::SinkExt;
    let world = world().await;
    let to_door = piped_door(&world);
    let mut phone = knocks(&to_door, Some(([1; 32], None)), 16).await;
    let challenge = heard(&mut phone).await;
    let asks = ask(&key(), "a phone", "phone", &challenge, WINDOW);
    phone.send(Message::text(asks.to_string())).await.unwrap();
    // It reads nothing more: what the door says of its asking waits.
    let answer = loop {
        if let Some((_, answer)) = world.paired.asking.lock().unwrap().pop() {
            break answer;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let ann = PersonId::new();
    let member = NewMember {
        person: ann,
        role: banda_kernel::access::Role::Member,
        name: Some("Ann".into()),
        root: None,
    };
    let came = Came {
        device: DeviceId::new(),
        by: Some(world.owner),
        member: Some(member),
    };
    assert!(answer.send(Ok(came)).is_ok());
    drop(phone);
    for _ in 0..100 {
        let listed = members(&world).await;
        let mut all = listed.as_array().unwrap().iter();
        if all.any(|one| one["person"] == json!(ann)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no member");
}

/// What the door at `address` says to `sent`, to its end, where it ends
/// the connection `within`; none where it waits longer. What is sent may
/// be cut short as the door ends the connection.
async fn said_to(address: std::net::SocketAddr, sent: &[u8], within: Duration) -> Option<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut tcp = tokio::net::TcpStream::connect(address).await.unwrap();
    let _ = tcp.write_all(sent).await;
    let mut heard = Vec::new();
    let read = tokio::time::timeout(within, tcp.read_to_end(&mut heard)).await;
    read.ok()
        .map(|_| String::from_utf8_lossy(&heard).into_owned())
}

/// A client's WebSocket upgrade at the door at `address`, then `frame`.
fn upgrade_then(address: std::net::SocketAddr, frame: &[u8]) -> Vec<u8> {
    let asked = format!(
        "GET /ws HTTP/1.1\r\nHost: {address}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    [asked.as_bytes(), frame].concat()
}

/// A client's frame head, masked as a client's is, for a text frame of
/// `length` bytes, of which none is sent yet.
fn frame_head(length: u64) -> Vec<u8> {
    let mut head = vec![0x81, 0x80 | 127];
    head.extend(length.to_be_bytes());
    head.extend([1, 2, 3, 4]);
    head
}

/// #2771: a device that says it brings its own network is asked for it
/// where the port takes one, and only then: it may send it past what an
/// ask may, up to its own bound, and within the time of a first frame.
/// What does not come whole and in time reaches the port as none, which
/// it counts as a refused network; a device that brings none, or a port
/// that takes none, sends nothing, and the port hears it brings none.
#[tokio::test]
async fn a_device_brings_its_network_once_asked_whole_and_in_time() {
    use futures::SinkExt;
    use tokio_tungstenite::tungstenite::Message;
    let world = world().await;
    let address = world.address;
    // It asks, saying whether it brings a network; the door's `asked`.
    let asks = |kind: &'static str, brings: bool| async move {
        let (mut socket, challenge) = knock(address, Some(BROWSER)).await;
        let mut asked = ask(&key(), "Ann's laptop", kind, &challenge, BROWSER);
        if brings {
            asked["network"] = json!(true);
        }
        say(&mut socket, asked).await;
        let asked = next(&mut socket).await;
        (socket, asked)
    };
    let network_of = |asked: &Value| {
        let code = asked["code"].as_str().unwrap();
        (world.paired.networks.lock().unwrap()).remove(code)
    };
    let entry = |pad: usize| json!({ "body": "x".repeat(pad), "signature": "s" });

    // Asked for it, it sends more than an ask may: as much as a machine
    // of its network vouches for at most (`VOUCHED_MOST` in the network
    // module).
    let (mut socket, asked) = asks("desktop", true).await;
    assert_eq!(asked["network"], true, "{asked}");
    let sent = json!({ "entries": [entry(10), entry((1 << 20) - 200)], "by": "its machine" });
    assert!(
        (1 << 20) - sent.to_string().len() < 200,
        "all but its bound"
    );
    say(&mut socket, json!({ "type": "network", "brought": sent })).await;
    let brought = network_of(&asked).unwrap().await.unwrap();
    assert_eq!(brought, Some(sent));

    // Past its bound: the connection ends, and the port hears it did not come.
    let (mut socket, asked) = asks("desktop", true).await;
    let past = json!({ "type": "network", "brought": [entry(1100 << 10)] });
    let _ = socket.send(Message::text(past.to_string())).await;
    let heard = tokio::time::timeout(Duration::from_secs(5), network_of(&asked).unwrap());
    assert!(heard.await.unwrap().is_err());

    // Nothing within the time of a first frame: the same, and its asking
    // waits on, for the port's answer.
    let (_socket, asked) = asks("desktop", true).await;
    let started = std::time::Instant::now();
    let heard = tokio::time::timeout(Duration::from_secs(15), network_of(&asked).unwrap());
    assert!(heard.await.unwrap().is_err());
    assert!(
        started.elapsed() >= Duration::from_secs(9),
        "{:?}",
        started.elapsed()
    );

    // It brings none: not asked, and the port hears so.
    let (_socket, asked) = asks("desktop", false).await;
    assert!(asked.get("network").is_none(), "{asked}");
    assert_eq!(network_of(&asked).unwrap().await, Ok(None));
    // The port takes none: not asked.
    let (_socket, asked) = asks("browser", true).await;
    assert!(asked.get("network").is_none(), "{asked}");
}

/// #3376, #3190: from its WebSocket upgrade until `admit` welcomes it, a
/// connection sends the door 64 KiB at most; past that the door ends it at
/// once, where it would wait for the rest. Welcomed, a session takes a
/// frame far larger, and what is no session's, an upload, is not bounded
/// by the door.
#[tokio::test]
async fn what_a_connection_sends_before_its_welcome_is_bounded_and_a_session_s_is_not() {
    let world = world().await;
    let address = world.address;
    // Half a first frame, within the bound: the door waits for the rest,
    // where it would end the connection at once.
    let half = upgrade_then(
        address,
        &[frame_head(100 << 10), vec![0; 32 << 10]].concat(),
    );
    let waits = said_to(address, &half, Duration::from_millis(500)).await;
    assert!(waits.is_none(), "waits within the bound");
    // Past it: ended at once. What the HTTP server read ahead with the
    // upgrade's head, before the bound holds, is no more than its buffer.
    let past = upgrade_then(
        address,
        &[frame_head(200 << 10), vec![0; 100 << 10]].concat(),
    );
    let ends = said_to(address, &past, Duration::from_secs(3)).await;
    assert!(ends.is_some(), "a first frame past the bound");
    // An upload past it is the upload's own.
    let mut upload = format!(
        "POST /up HTTP/1.1\r\nHost: {address}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        200 << 10
    )
    .into_bytes();
    upload.extend(vec![b'u'; 200 << 10]);
    let answered = said_to(address, &upload, Duration::from_secs(5)).await;
    assert!(answered.unwrap().ends_with("204800"));

    // Welcomed, a session takes a frame of 1 MiB.
    let (mut socket, challenge) = knock(address, Some(WINDOW)).await;
    say(
        &mut socket,
        hello(world.device, &world.key, &challenge, WINDOW),
    )
    .await;
    assert_eq!(next(&mut socket).await["type"], "welcome");
    let large = json!({
        "type": "call", "id": 1, "method": "seen.device", "params": { "pad": "x".repeat(1 << 20) }
    });
    say(&mut socket, large).await;
    let answered = next(&mut socket).await;
    assert_eq!(answered["id"], 1, "{answered}");
}
