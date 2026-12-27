use super::*;
use std::sync::atomic::AtomicBool;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

const MACHINE_SEED: [u8; 32] = [7; 32];
const WAIT: Duration = Duration::from_secs(20);

/// A door of the test's own on `pipe`: it says the `Origin` it heard as
/// its first frame, then says each frame back, but `"silence"`, which it
/// never answers.
async fn door<P>(pipe: P)
where
    P: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut origin = String::new();
    let mut path = String::new();
    // The callback's refusal is the library's type, whatever its size.
    #[expect(clippy::result_large_err)]
    let heard = |request: &Request, response: Response| {
        path = request.uri().path().to_owned();
        if let Some(said) = request.headers().get("Origin") {
            origin = said.to_str().unwrap().to_owned();
        }
        Ok(response)
    };
    let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(pipe, heard).await else {
        return;
    };
    assert_eq!(path, DOOR_PATH);
    socket.send(Message::text(origin)).await.unwrap();
    while let Some(Ok(frame)) = socket.next().await {
        match frame {
            Message::Text(text) if text.as_str() != "silence" => {
                socket.send(Message::Text(text)).await.unwrap();
            }
            _ => {}
        }
    }
}

/// A machine of the test's own at `relay`, with [`door`] on each stream:
/// its address.
async fn a_machine(relay: &RelayUrl) -> (String, Endpoint) {
    a_machine_that(relay, Arc::default()).await
}

/// [`a_machine`], whose door refuses each socket asked while `refuses`.
async fn a_machine_that(relay: &RelayUrl, refuses: Arc<AtomicBool>) -> (String, Endpoint) {
    let seed = MACHINE_SEED;
    let machine = endpoint(&seed, relay.clone(), vec![ALPN.to_vec()])
        .ca_tls_config(iroh::tls::CaTlsConfig::insecure_skip_verify())
        .bind()
        .await
        .unwrap();
    let accepts = machine.clone();
    tokio::spawn(async move {
        while let Some(incoming) = accepts.accept().await {
            let refuses = refuses.clone();
            tokio::spawn(async move {
                let Ok(connection) = incoming.await else {
                    return;
                };
                while let Ok((mut send, recv)) = connection.accept_bi().await {
                    if refuses.load(Ordering::Relaxed) {
                        let no = b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n";
                        let _ = send.write_all(no).await;
                        let _ = send.finish();
                        continue;
                    }
                    tokio::spawn(door(tokio::io::join(recv, send)));
                }
            });
        }
    });
    let host_key = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&seed).public().as_bytes());
    (super::machine(&host_key, relay.as_str()).unwrap(), machine)
}

async fn next(heard: &mut mpsc::Receiver<Heard>) -> Heard {
    (tokio::time::timeout(WAIT, heard.recv()).await)
        .expect("the socket says something")
        .expect("the socket is there")
}

async fn opened(heard: &mut mpsc::Receiver<Heard>) {
    assert!(matches!(next(heard).await, Heard::Open { .. }));
}

fn a_link() -> Link {
    Link::new(&[9u8; 32], ORIGIN.to_owned()).unwrap()
}

/// Two sessions of the Device are two sockets on one connection, and the
/// door hears the link's origin on each (ADR 0202, decisions 4 and 5).
#[tokio::test(flavor = "multi_thread")]
async fn two_sockets_to_a_machine_share_one_connection_and_say_the_link_s_origin() {
    let (_, relay, _server) = iroh::test_utils::run_relay_server().await.unwrap();
    let (address, _machine) = a_machine(&relay).await;
    let link = a_link();

    let (says, mut frame) = mpsc::channel(8);
    let first = link.open(&address, says).await.unwrap();
    opened(&mut frame).await;
    assert_eq!(
        next(&mut frame).await,
        Heard::Text("https://phone.banda.test".to_owned())
    );

    let (says, mut page) = mpsc::channel(8);
    let second = link.open(&address, says).await.unwrap();
    opened(&mut page).await;
    assert_eq!(
        next(&mut page).await,
        Heard::Text("https://phone.banda.test".to_owned())
    );
    assert_eq!(link.dialled(), 1);

    first.send("to the frame".to_owned());
    second.send("to the page".to_owned());
    assert_eq!(
        next(&mut frame).await,
        Heard::Text("to the frame".to_owned())
    );
    assert_eq!(next(&mut page).await, Heard::Text("to the page".to_owned()));

    first.close();
    assert_eq!(
        next(&mut frame).await,
        Heard::Closed("closed here".to_owned())
    );
    // The other session lives on.
    second.send("still here".to_owned());
    assert_eq!(next(&mut page).await, Heard::Text("still here".to_owned()));
}

/// A frame the door never answers is not the link's business: it says
/// nothing, sends nothing again and keeps the socket.
#[tokio::test(flavor = "multi_thread")]
async fn a_lost_answer_is_not_the_link_s() {
    let (_, relay, _server) = iroh::test_utils::run_relay_server().await.unwrap();
    let (address, _machine) = a_machine(&relay).await;
    let link = a_link();
    let (says, mut heard) = mpsc::channel(8);
    let socket = link.open(&address, says).await.unwrap();
    opened(&mut heard).await;
    next(&mut heard).await;

    socket.send("silence".to_owned());
    let waited = tokio::time::timeout(Duration::from_millis(500), heard.recv()).await;
    assert!(waited.is_err(), "the link said {waited:?}");
    socket.send("after".to_owned());
    assert_eq!(next(&mut heard).await, Heard::Text("after".to_owned()));
}

/// After a pause, as the app comes back from the background, the next
/// socket dials anew; the one open before has ended.
#[tokio::test(flavor = "multi_thread")]
async fn a_paused_link_dials_anew() {
    let (_, relay, _server) = iroh::test_utils::run_relay_server().await.unwrap();
    let (address, _machine) = a_machine(&relay).await;
    let link = a_link();
    let (says, mut heard) = mpsc::channel(8);
    let _socket = link.open(&address, says).await.unwrap();
    opened(&mut heard).await;
    next(&mut heard).await;

    link.pause().await;
    assert!(matches!(next(&mut heard).await, Heard::Closed(_)));

    let (says, mut heard) = mpsc::channel(8);
    let _again = link.open(&address, says).await.unwrap();
    opened(&mut heard).await;
    assert_eq!(link.dialled(), 2);
}

/// A socket the door refuses ends alone: the session open on the same
/// connection lives on, and the next socket dials nothing anew.
#[tokio::test(flavor = "multi_thread")]
async fn a_socket_the_door_refuses_ends_no_other() {
    let (_, relay, _server) = iroh::test_utils::run_relay_server().await.unwrap();
    let refuses = Arc::new(AtomicBool::new(false));
    let (address, _machine) = a_machine_that(&relay, refuses.clone()).await;
    let link = a_link();
    let (says, mut frame) = mpsc::channel(8);
    let first = link.open(&address, says).await.unwrap();
    opened(&mut frame).await;
    next(&mut frame).await;

    refuses.store(true, Ordering::Relaxed);
    let (says, _page) = mpsc::channel(8);
    let refused = link.open(&address, says).await;
    assert!(refused.is_err(), "the door refused the socket");

    refuses.store(false, Ordering::Relaxed);
    first.send("still here".to_owned());
    assert_eq!(next(&mut frame).await, Heard::Text("still here".to_owned()));
    let (says, mut page) = mpsc::channel(8);
    let _second = link.open(&address, says).await.unwrap();
    opened(&mut page).await;
    assert_eq!(link.dialled(), 1);
}

/// A dial to a machine that is off holds its own slot alone: a socket to
/// another machine opens meanwhile, and a pause does not wait for it.
#[tokio::test(flavor = "multi_thread")]
async fn a_dial_to_a_machine_that_is_off_delays_no_other_and_no_pause() {
    let (_, relay, _server) = iroh::test_utils::run_relay_server().await.unwrap();
    let (address, _machine) = a_machine(&relay).await;
    let off = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[3u8; 32]).public().as_bytes());
    let off = super::machine(&off, relay.as_str()).unwrap();
    let link = Arc::new(a_link());

    let dials = link.clone();
    let (says, _never) = mpsc::channel(8);
    let dial = tokio::spawn(async move { dials.open(&off, says).await.map(|_| ()) });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !dial.is_finished(),
        "the dial to the machine that is off waits"
    );

    let within = ANSWERS_WITHIN / 3;
    let (says, mut heard) = mpsc::channel(8);
    let opens = tokio::time::timeout(within, link.open(&address, says)).await;
    let _socket = opens
        .expect("the other machine's dial did not wait")
        .unwrap();
    opened(&mut heard).await;

    (tokio::time::timeout(within, link.pause()).await).expect("the pause waited for no dial");
    let ended = tokio::time::timeout(within, dial).await;
    assert!(
        ended
            .expect("the dial ended with its endpoint")
            .unwrap()
            .is_err()
    );
}

/// The local kind of address: an engine on the device itself has no
/// dial, so a test opens the same socket over a pipe of the process. No
/// Person has it: [`Link::open`] refuses it in words.
#[tokio::test]
async fn a_local_address_is_a_kind_and_built_for_no_one_yet() {
    assert_eq!(Address::read(LOCAL), Ok(Address::Local));
    let (says, _heard) = mpsc::channel(8);
    let refused = a_link().open(LOCAL, says).await.err().unwrap();
    assert_eq!(
        refused.to_string(),
        "an engine on this device is not built yet"
    );

    let (here, there) = tokio::io::duplex(64 * 1024);
    tokio::spawn(door(there));
    let (says, mut heard) = mpsc::channel(8);
    let socket = over(
        here,
        "https://phone.banda.test",
        "local".to_owned(),
        says,
        || None,
    )
    .await
    .unwrap();
    assert_eq!(
        next(&mut heard).await,
        Heard::Open {
            road: "local".to_owned()
        }
    );
    assert_eq!(
        next(&mut heard).await,
        Heard::Text("https://phone.banda.test".to_owned())
    );
    socket.send("hello".to_owned());
    assert_eq!(next(&mut heard).await, Heard::Text("hello".to_owned()));
}

#[test]
fn an_address_is_a_machine_s_key_at_its_relay_or_local() {
    let key = a_link().public_key();
    let address = machine(&key, "https://relay.banda.test").unwrap();
    let Ok(Address::Machine { host, relay }) = Address::read(&address) else {
        panic!("{address} is a machine's");
    };
    assert_eq!(URL_SAFE_NO_PAD.encode(host.as_bytes()), key);
    assert_eq!(relay, "https://relay.banda.test".parse().unwrap());
    assert!(machine("not a key", "https://relay.banda.test").is_err());
    assert!(machine(&key, "not a relay").is_err());
    for other in ["", "machine:", &key, "https://arc.example.ts.net"] {
        assert!(Address::read(other).is_err(), "{other}");
    }
}

#[test]
fn the_device_s_key_signs_and_a_signature_is_checked() {
    let link = a_link();
    let sig = link.sign(b"a nonce");
    assert!(verify(&link.public_key(), b"a nonce", &sig));
    assert!(!verify(&link.public_key(), b"another", &sig));
    let other = Link::new(&[1u8; 32], "https://phone.banda.test".to_owned()).unwrap();
    assert!(!verify(&other.public_key(), b"a nonce", &sig));
    assert!(!verify("not a key", b"a nonce", &sig));
    assert!(!verify(&link.public_key(), b"a nonce", "not a signature"));
}

/// RFC 4231's second test case.
#[test]
fn an_invitation_s_proof_is_hmac_sha_256() {
    let secret = URL_SAFE_NO_PAD.encode("Jefe");
    let proof = hmac(&secret, b"what do ya want for nothing?").unwrap();
    let hex: String = (bytes_of(&proof).unwrap().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        hex,
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    assert!(hmac("not base64url!", b"x").is_err());
}

#[test]
fn random_bytes_are_as_many_as_asked_and_bounded() {
    assert_eq!(bytes_of(&random(32).unwrap()).unwrap().len(), 32);
    assert_ne!(random(32).unwrap(), random(32).unwrap());
    assert!(random(RANDOM_MOST + 1).is_err());
}

#[test]
fn an_origin_is_what_a_header_takes() {
    assert!(Link::new(&[9u8; 32], "https://phone\n.banda.test".to_owned()).is_err());
}

/// The door's path is the kernel's to say: this crate cannot depend on
/// the kernel, so it holds its copy equal.
#[test]
fn the_door_s_path_is_the_one_api_rs_says() {
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kernel/src/api.rs");
    let api = std::fs::read_to_string(api).unwrap();
    assert!(api.contains(&format!("pub const PATH: &str = \"{DOOR_PATH}\";")));
}

const ORIGIN: &str = "https://phone.banda.test";

/// What the frame's listener was told of a socket's end.
struct Told(std::sync::mpsc::SyncSender<(u64, String)>);

impl process::Hears for Told {
    fn on_open(&self, _: u64, _: String) {}
    fn on_text(&self, _: u64, _: String) {}
    fn on_closed(&self, socket: u64, why: String) {
        let _ = self.0.try_send((socket, why));
    }
}

fn told() -> (Arc<Told>, std::sync::mpsc::Receiver<(u64, String)>) {
    let (tells, told) = std::sync::mpsc::sync_channel(8);
    (Arc::new(Told(tells)), told)
}

/// The process's one link: nothing before it starts, the key of its seed
/// once it has, a dial that failed told as the socket's end, and a second
/// start in place of the first. One test, since the link is the process's.
#[test]
fn a_process_has_one_link_and_a_second_start_replaces_it() {
    assert_eq!(process::sign("said".into()), Err(LinkError::NotStarted));
    assert_eq!(
        process::open(1, LOCAL.into(), None),
        Err(LinkError::NotStarted)
    );
    assert!(process::start(vec![7; 31], ORIGIN.into(), told().0).is_err());

    let (hears, heard) = told();
    let key = process::start(vec![7; 32], ORIGIN.into(), hears).unwrap();
    let same = Link::new(&[7; 32], ORIGIN.into()).unwrap();
    assert_eq!(key, same.public_key());
    let sig = process::sign("said".into()).unwrap();
    assert!(verify(&key, b"said", &sig));

    process::open(4, "nowhere".into(), None).unwrap();
    let (socket, why) = heard.recv_timeout(WAIT).unwrap();
    assert_eq!(socket, 4);
    assert!(why.contains("address"), "{why}");
    // A socket that ended, and one never opened, take a frame and a close.
    process::send(4, "late".into());
    process::close(9);

    // Cancel and pause must stop even a temporary endpoint on its way
    // to a machine that never answers.
    let address = machine(&key, "https://127.0.0.1:1").unwrap();
    for id in [5, 6] {
        process::open(id, address.clone(), Some(URL_SAFE_NO_PAD.encode([6; 32]))).unwrap();
        if id == 5 {
            process::close(id);
        } else {
            process::pause();
        }
        let (ended, _) = heard.recv_timeout(ANSWERS_WITHIN / 3).unwrap();
        assert_eq!(ended, id);
    }
    let second = process::start(vec![8; 32], ORIGIN.into(), told().0).unwrap();
    assert_ne!(second, key);
    process::pause();
}

/// A private relay that knows the machine, then the pass or the phone.
#[derive(Debug)]
struct Admission {
    allowed: std::sync::Mutex<Vec<PublicKey>>,
    seen: std::sync::Mutex<Vec<PublicKey>>,
}

impl iroh_relay::server::AccessControl for Admission {
    async fn on_connect(
        &self,
        request: &iroh_relay::server::ClientRequest,
    ) -> iroh_relay::server::Access {
        let id = request.endpoint_id();
        self.seen.lock().unwrap().push(id);
        if self.allowed.lock().unwrap().contains(&id) {
            iroh_relay::server::Access::Allow
        } else {
            iroh_relay::server::Access::Deny {
                reason: Some("not authorized".to_owned()),
            }
        }
    }
}

async fn listed(key: PublicKey) -> (Arc<Admission>, RelayUrl, iroh_relay::server::Server) {
    let list = Arc::new(Admission {
        allowed: std::sync::Mutex::new(vec![SecretKey::from_bytes(&MACHINE_SEED).public(), key]),
        seen: Default::default(),
    });
    let (_, relay, server) = iroh::test_utils::run_relay_server_with_access(false, list.clone())
        .await
        .unwrap();
    (list, relay, server)
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_pairing_socket_comes_by_the_pass() {
    // The engine's fixed vector in vouched.rs.
    let pass = key_of("-axrhc76lrLy7RSWxQsSB-wRbIT2wIhWKRnGKhIPB8I").unwrap();
    let (list, relay, _server) = listed(pass).await;
    let (address, _machine) = a_machine(&relay).await;
    let link = a_link();
    let device = key_of(&link.public_key()).unwrap();
    let secret = URL_SAFE_NO_PAD.encode([7; 32]);
    let (says, mut heard) = mpsc::channel(8);
    let pairing = link.open_with(&address, Some(&secret), says).await.unwrap();
    opened(&mut heard).await;
    let temporary = pairing.pass.as_ref().unwrap().endpoint.clone();
    assert_eq!(temporary.id(), pass);
    assert!(!list.seen.lock().unwrap().contains(&device));
    assert!(link.endpoints.lock().await.is_empty());
    assert!(link.connections.lock().unwrap().is_empty());

    // The first normal socket can race the pairing socket's close.
    list.allowed.lock().unwrap().push(device);
    let (says, mut session) = mpsc::channel(8);
    let own = link.open(&address, says).await.unwrap();
    opened(&mut session).await;
    assert!(list.seen.lock().unwrap().contains(&device));
    pairing.close();
    drop(pairing);
    tokio::time::timeout(ANSWERS_WITHIN / 3, temporary.closed())
        .await
        .unwrap();
    next(&mut session).await;
    own.send("still here".to_owned());
    assert_eq!(
        next(&mut session).await,
        Heard::Text("still here".to_owned())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_relay_denial_falls_back_to_the_device() {
    let link = a_link();
    let device = key_of(&link.public_key()).unwrap();
    let (list, relay, _server) = listed(device).await;
    let (address, _machine) = a_machine(&relay).await;
    let secret = URL_SAFE_NO_PAD.encode([6; 32]);
    let (says, mut heard) = mpsc::channel(8);
    let pairing = link.open_with(&address, Some(&secret), says).await.unwrap();
    opened(&mut heard).await;
    assert!(pairing.pass.is_none());
    let pass = SecretKey::from_bytes(&pass_seed(&[6; 32])).public();
    {
        let seen = list.seen.lock().unwrap();
        let first = |key| seen.iter().position(|id| *id == key).unwrap();
        assert!(first(pass) < first(device));
    }
    let (says, _) = mpsc::channel(8);
    assert!(link.open_with(&address, Some("bad"), says).await.is_err());
    let (says, _) = mpsc::channel(8);
    let why = Link::new(&[8; 32], ORIGIN.into())
        .unwrap()
        .open_with(&address, Some(&secret), says)
        .await
        .err()
        .unwrap();
    assert_eq!(
        why.to_string(),
        "the relay refuses this device (not authorized)"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_door_refusal_never_tries_another_key() {
    let pass = SecretKey::from_bytes(&pass_seed(&[6; 32])).public();
    let (list, relay, _server) = listed(pass).await;
    let (address, _machine) = a_machine_that(&relay, Arc::new(AtomicBool::new(true))).await;
    let link = a_link();
    let (says, _) = mpsc::channel(8);
    let secret = URL_SAFE_NO_PAD.encode([6; 32]);
    assert!(link.open_with(&address, Some(&secret), says).await.is_err());
    assert!(list.seen.lock().unwrap().contains(&pass));
    assert!(link.endpoints.lock().await.is_empty());
}
