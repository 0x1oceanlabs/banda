//! Multi-machine networks: host-key moves, admission, revocation and log sharing.

use super::*;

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
