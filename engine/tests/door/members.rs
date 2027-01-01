//! Per-member backups, accounts, GitHub tokens, marks, secrets and agent rights.

use super::pairing::holding;
use super::*;

/// A member connects a Harness account of their own on a team's machine,
/// kept for them in its entry (ADR 0179, decision 18): in a folder Banda
/// makes, never one already on the machine, and never as the machine's
/// start.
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
async fn heard_until(socket: &mut Socket, done: impl Fn(&Value) -> bool) -> Vec<Value> {
    let mut heard = vec![next(socket).await];
    while !done(heard.last().unwrap()) {
        heard.push(next(socket).await);
    }
    heard
}

/// The facts among `frames`.
fn facts(frames: Vec<Value>) -> Vec<Value> {
    let events = frames.into_iter().filter(|frame| frame["type"] == "event");
    events.map(|frame| frame["event"].clone()).collect()
}

/// The marks a Person makes of a Task are told to them alone, on each
/// device of theirs: no member and no viewer hears another's, from before
/// they came or as it is made, and an Agent hears its Person's until
/// another writes in its Task (#3425).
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

/// The owner's Agent in a Project they do not trust changes their own
/// settings, as the screen's volume, and none of the machine's own, as
/// files.toml's `pinned`, which ask `Administer` of an Agent there
/// (#4198).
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

/// An engine killed before its kernel's word on a device an invitation
/// paired has it nowhere once it starts again, whether it brings a Person in
/// or is a member's further one; killed after the word, it has it in.
#[tokio::test(flavor = "multi_thread")]
async fn a_device_comes_in_after_a_kill_only_where_the_kernel_had_taken_it_in() {
    let mut engine = Engine::start_served();
    let (bo, phone) = (key(), key());
    let (person, device, session) = a_member_comes_in(&engine, &bo).await;
    drop(session);
    let members = |engine: &Engine| {
        let members = engine.banda(&["call", "members.list"])["ok"].clone();
        members.as_array().unwrap().len()
    };
    // What a Person new here comes in by, and the member's further device.
    let secrets = async |engine: &Engine| {
        let params = r#"{"role":"member","name":"Cy"}"#;
        let made = engine.banda(&["call", "network.invite", "--params", params]);
        let (mut session, welcome) = come_in_from(engine.door(), &device, &bo, Some(BROWSER)).await;
        assert_eq!(welcome["type"], "welcome", "{welcome}");
        let further = commanded(&mut session, "network.invite", None, json!({})).await;
        let further = secret_in(&mut session, &further).await;
        [secret_of(engine, &made), further]
    };
    let asks = async |engine: &Engine, secret: &str, key: &Ed25519KeyPair| {
        let holds = |nonce: &str| proof(secret, nonce, key);
        let asked = ask_invited(engine.door(), key, "New", Some(&holds)).await;
        assert_eq!(asked.2["type"], "asked", "{}", asked.2);
        asked.0
    };

    // The new Person's word waits for the machine's log, and the next word
    // for that one.
    let [new, further] = secrets(&engine).await;
    let log = engine.dir.path().join("state/machine/project.sqlite3");
    let log = rusqlite::Connection::open(log).unwrap();
    log.busy_timeout(Duration::from_secs(10)).unwrap();
    log.execute_batch("BEGIN IMMEDIATE").unwrap();
    let tablet = key();
    let waits = async |socket: &mut Socket| {
        let said = tokio::time::timeout(Duration::from_millis(400), next(socket)).await;
        assert!(said.is_err(), "no word yet: {said:?}");
    };
    let mut first = asks(&engine, &new, &phone).await;
    waits(&mut first).await;
    let mut second = asks(&engine, &further, &tablet).await;
    waits(&mut second).await;
    let dir = engine.killed();
    // Nothing on the disk says so, for this Banda or an older one to find.
    // Read only now: a process that closes a file of SQLite's lets go of its
    // own locks on it, `log`'s too.
    for (which, key) in [("phone", &phone), ("tablet", &tablet)] {
        let found = holding(&dir.path().join("state"), public(key).as_bytes());
        assert!(found.is_none(), "{which}: {found:?}");
    }
    drop((log, first, second));

    engine = Engine::start_served_in(dir);
    assert_eq!(members(&engine), 2);
    for key in [&phone, &tablet] {
        // One that is paired would hear so at once.
        let (mut socket, _, said) = ask(engine.door(), key, "New").await;
        assert_eq!(said["type"], "asked", "{said}");
        waits(&mut socket).await;
    }
    let listed = engine.banda(&["devices", "list"]);
    let devices = listed["ok"]["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 1, "{listed}");

    // Each comes in by an invitation made now, and is in after a kill.
    let [new, further] = secrets(&engine).await;
    let phones = invited_in(&engine, &new, &phone, "New").await;
    let tablets = invited_in(&engine, &further, &tablet, "New").await;
    engine = Engine::start_served_in(engine.killed());
    assert_eq!(members(&engine), 3);
    for (id, key) in [(&phones, &phone), (&tablets, &tablet)] {
        let (_, said) = come_in_from(engine.door(), id, key, Some(BROWSER)).await;
        assert_eq!(said["type"], "welcome", "{said}");
    }
    let kept = std::fs::read(engine.dir.path().join("state/members-devices.json")).unwrap();
    let kept: Vec<Value> = serde_json::from_slice(&kept).unwrap();
    let tablets = (kept.into_iter()).find(|one| one["id"] == tablets);
    assert_eq!(tablets.unwrap()["person"], person);
}
