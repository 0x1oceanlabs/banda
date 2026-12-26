//! Push delivery, device targeting and opening panes where the person is.

use super::*;

/// Where a push reaches a device, as its browser's subscription has it:
/// nowhere, so the engine says in its log that none went.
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
async fn a_phone_takes_pushes(engine: &Engine) -> Socket {
    let key = key();
    let made = engine.banda(&["call", "network.invite", "--params", "{}"]);
    let phone = invited_in(engine, &secret_of(engine, &made), &key, "The phone").await;
    let (mut owner, _) = come_in_from(engine.door(), &phone, &key, Some(BROWSER)).await;
    let said = commanded(&mut owner, "network.push_to", None, pushes_nowhere()).await;
    assert!(said["error"].is_null(), "{said}");
    owner
}

/// How many calls the engine tried to push in vain, to `device` or to any.
fn not_pushed(engine: &Engine, device: Option<&Value>) -> usize {
    let device = device.map_or("", |device| device.as_str().unwrap());
    (logged(engine).lines())
        .filter(|line| line.contains("a call was not pushed") && line.contains(device))
        .count()
}

/// A call in a Project made a moment ago is told at once, as in any other:
/// the engine hears that the Project came, and reads them by no clock
/// (#3733). By one of 2 s, five of them came 9 s late in all.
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
