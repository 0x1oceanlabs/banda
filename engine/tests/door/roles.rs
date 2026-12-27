//! Members, admins, viewers, device management and role-scoped settings.

use super::*;

/// #5168: the relay lets a member's device dial the network's other
/// machines, so their doors are what refuses it: a `hello` by its own key,
/// true as it is, proves no device there, and that machine lists none.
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
struct Hers {
    machine: Engine,
    laptop: Ed25519KeyPair,
    /// The laptop's session on her machine.
    own: Socket,
}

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
async fn brings(socket: &mut Socket, brought: &Value) -> Value {
    say(socket, json!({ "type": "network", "brought": brought })).await;
    next(socket).await
}

/// #2771: a member's device that brings its own Banda's network comes in
/// as the Person she is there, once her own machine says of this very
/// connection that the device is hers now, at a door that asks. Her log alone, or a word her
/// machine gave for an earlier connection, lets in no one.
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

/// Waits until no device of `person`, removed from the machine of `engine`, is
/// one of it: they go just after their Person does.
fn devices_go(engine: &Engine, person: &Value) {
    let gone = || {
        let listed = engine.banda(&["devices", "list"]);
        let devices = listed["ok"]["devices"].as_array()?.clone();
        (devices.iter().all(|one| one["person"] != *person)).then_some(())
    };
    common::wait_for(Duration::from_secs(10), gone).expect("their devices removed");
}

/// #5369: a member is removed and let in again as themselves, with the
/// Project open all along: what they had waiting there ended with the
/// removal, and what they write since goes on.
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
    // Until then her laptop is let in as the device it was, not anew.
    devices_go(&engine, &ann);
    let mut session = comes_in().await;
    let since = commanded(&mut session, "agents.send", Some(&work), says("since")).await;
    owner("agents.resume", json!({ "thread": works["task"] }));
    becomes(&since["ok"], "done");
    becomes(&before["ok"], "stopped");
}

/// A machine's own settings are changed by an owner or an admin, those it
/// keeps for its owner by the owner alone; a member changes none of them,
/// and a viewer nothing (P1-1, #4198). `settings.read` says so of the
/// machine's in the words a change is refused with.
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
    devices_go(&engine, &ann);
    let (_, goodbye) = come_in_from(engine.door(), &second, &laptop, Some(BROWSER)).await;
    assert_eq!(goodbye["reason"]["code"], "revoked", "{goodbye}");
}

/// A Person removes a device of their own, and no other: whose it is, the
/// Person their session is signed in as says (#4121).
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
    // The machine's log is an admin's: a member gets the rest of a report,
    // the folder too, and its text is the owner's own.
    let whole = engine.banda(&["call", "problems.problem", "--params", &problem.to_string()]);
    assert_ne!(whole["ok"]["logs"], json!([]), "{whole}");
    assert!(whole["ok"]["checkout"].is_string(), "{whole}");
    let read = commanded(&mut session, "problems.problem", None, problem.clone()).await;
    assert_eq!(read["ok"]["logs"], json!([]), "{read}");
    assert_eq!(read["ok"]["checkout"], whole["ok"]["checkout"], "{read}");
    assert_eq!(read["ok"]["text"], whole["ok"]["text"], "{read}");
    role("admin");
    let read = commanded(&mut session, "problems.problem", None, problem.clone()).await;
    assert_ne!(read["ok"]["logs"], json!([]), "{read}");
    role("member");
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
    assert_eq!(read["ok"]["text"], whole["ok"]["text"], "{read}");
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
