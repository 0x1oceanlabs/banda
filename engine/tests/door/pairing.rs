//! The door's HTTP surface, device pairing, browser approval and invitations.

use super::*;
use banda_kernel::devices::{paired_message, welcome_message};
use ring::signature::{ED25519, UnparsedPublicKey};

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

/// The first file under `dir` that holds `what`.
#[cfg(unix)]
pub(super) fn holding(dir: &std::path::Path, what: &[u8]) -> Option<std::path::PathBuf> {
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
