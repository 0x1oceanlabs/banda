use super::*;

#[tokio::test]
async fn an_agent_works_in_the_project_but_may_not_manage_it() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let agent = Participant::Agent(AgentId::new());

    add(&kernel, agent, &project, "by an agent").await.unwrap();
    let purge = kernel
        .call(
            agent,
            "notes.purge",
            Some(project.id),
            Some(CommandId::new()),
            Value::Null,
        )
        .await;
    assert_eq!(purge.unwrap_err().code, Code::Forbidden);
    let create = create_project(&kernel, agent, CommandId::new(), "Mine").await;
    assert_eq!(create.unwrap_err().code, Code::Forbidden);
    let stranger = add(
        &kernel,
        Participant::Person(PersonId::new()),
        &project,
        "no",
    )
    .await;
    assert_eq!(stranger.unwrap_err().code, Code::Forbidden);
    let unknown = kernel
        .call(
            Participant::Person(owner),
            "nobody.add",
            Some(project.id),
            None,
            Value::Null,
        )
        .await;
    assert_eq!(unknown.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn the_api_refuses_strangers_and_follows_events_without_gaps() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, Participant::Person(owner), &project, "before")
        .await
        .unwrap();

    let address = serve(&kernel, owner).await;

    let (_, refused) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "guess" }),
    )
    .await;
    assert_eq!(refused["type"], "goodbye");
    assert_eq!(refused["reason"]["code"], "forbidden");
    let (_, old) = connect(
        address,
        json!({ "type": "hello", "protocol": 0, "token": "secret" }),
    )
    .await;
    assert_eq!(old["reason"]["code"], "protocol");

    let (mut socket, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret", "later": "ignored" }),
    )
    .await;
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["modules"], json!(["notes"]));

    let (mut stranger, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "stranger" }),
    )
    .await;
    let peek = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0 });
    stranger
        .send(Message::text(peek.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut stranger).await["error"]["code"], "forbidden");

    let list = json!({ "type": "call", "id": 1, "method": "notes.list", "project": project.id });
    socket.send(Message::text(list.to_string())).await.unwrap();
    let view = next(&mut socket).await;
    assert_eq!(view["ok"]["items"], json!(["before"]));
    let at = view["ok"]["at"].as_i64().unwrap();

    let follow = json!({ "type": "subscribe", "id": 2, "project": project.id, "after": at, "filter": { "module": "notes" } });
    socket
        .send(Message::text(follow.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 2);

    let command = CommandId::new();
    let send = json!({
        "type": "call", "id": 3, "method": "notes.add", "project": project.id,
        "command": command, "params": { "text": "after" }
    });
    socket.send(Message::text(send.to_string())).await.unwrap();
    let mut frames = [next(&mut socket).await, next(&mut socket).await];
    frames.sort_by_key(|f| f["type"].as_str().unwrap_or_default().to_owned());
    assert_eq!(frames[0]["type"], "event");
    assert_eq!(frames[0]["event"]["payload"]["text"], "after");
    assert_eq!(
        frames[0]["event"]["seq"],
        at + 1,
        "no event before the view's position, no gap after it"
    );
    assert_eq!(frames[1]["type"], "result");
    assert_eq!(
        frames[1]["at"],
        at + 1,
        "a command's answer carries its place in the log"
    );
    assert!(view.get("at").is_none(), "a call's answer has none");

    socket
        .send(Message::text(r#"{"type":"call","id":4}"#))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["error"]["code"], "invalid");
}

/// A follower of a view far behind the log's head reads the view again
/// rather than hear each event it missed, and following on from the view it
/// read it is not told so twice; one with the events alone, or not so far
/// behind, hears them all (#4826).
#[tokio::test]
async fn a_view_far_behind_reads_again_once_and_events_alone_are_heard_whole() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let by = Participant::Person(owner);
    let many = json!({ "count": 5_001 });
    let wrote = kernel.call(
        by,
        "notes.many",
        Some(project.id),
        Some(CommandId::new()),
        many,
    );
    wrote.await.unwrap();
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let address = serve(&kernel, owner).await;
    let (mut socket, _) = connect(address, hello.clone()).await;
    let notes = json!({ "module": "notes" });
    let follow = |id: u64, after: i64, view: bool, filter: &Value| json!({ "type": "subscribe", "id": id, "project": project.id, "after": after, "filter": filter, "view": view });
    let list = json!({ "type": "call", "id": 9, "method": "notes.list", "project": project.id });
    say(&mut socket, list).await;
    let head = next(&mut socket).await["ok"]["at"].as_i64().unwrap();
    let first = head - 5_001;

    // Far behind, a view is read again.
    say(&mut socket, follow(1, first, true, &notes)).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 1);
    let resync = json!({ "type": "resync", "subscription": 1 });
    assert_eq!(next(&mut socket).await, resync);
    // Followed on from the view read again, it is not told so twice: it
    // hears what comes next.
    say(&mut socket, follow(2, head, true, &notes)).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 2);
    add(&kernel, by, &project, "next").await.unwrap();
    let heard = next(&mut socket).await;
    assert_eq!(heard["event"]["seq"], head + 1, "{heard}");

    // With the events alone, or a view just inside the bound, each is heard
    // from where it was, on a socket of its own; and a view whose filter
    // hears few of them is as near as what it hears, not as the log.
    let feed = json!({ "module": "notes", "subject": "feed" });
    for (id, after, view, filter, first_heard) in [
        (3, first, false, &notes, first + 1),
        (4, head + 1 - 5_000, true, &notes, head + 1 - 5_000 + 1),
        (5, first, true, &feed, head + 1),
    ] {
        let (mut socket, _) = connect(address, hello.clone()).await;
        say(&mut socket, follow(id, after, view, filter)).await;
        assert_eq!(next(&mut socket).await["ok"]["subscription"], id);
        let heard = next(&mut socket).await;
        assert_eq!(heard["event"]["seq"], first_heard, "{id}: {heard}");
    }
}

/// A follower that asks is told how far it passed the log: as it catches
/// up, then once each thousand events of the log, however few of them it
/// hears; never before an event up to there that it hears, so one that
/// follows on from there loses none. One that did not ask, as a client
/// that decodes each frame strictly, is told nothing of it (#4865).
#[tokio::test]
async fn a_follower_that_asks_is_told_how_far_it_passed_the_log_and_no_other_is() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let by = Participant::Person(owner);
    // Events the followers below do not hear.
    let many = |count: u64| {
        let many = json!({ "count": count });
        kernel.call(
            by,
            "notes.many",
            Some(project.id),
            Some(CommandId::new()),
            many,
        )
    };
    add(&kernel, by, &project, "first").await.unwrap();
    many(1_500).await.unwrap();
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let address = serve(&kernel, owner).await;
    let (mut asks, _) = connect(address, hello.clone()).await;
    let (mut strict, _) = connect(address, hello).await;
    let list = json!({ "type": "call", "id": 9, "method": "notes.list", "project": project.id });
    say(&mut asks, list).await;
    let head = next(&mut asks).await["ok"]["at"].as_i64().unwrap();
    let first = head - 1_500;
    let feed = json!({ "module": "notes", "subject": "feed" });
    let follow = |id: u64, after: i64, passed: bool| json!({ "type": "subscribe", "id": id, "project": project.id, "after": after, "filter": feed, "passed": passed });
    let passed = |id: u64, at: i64| json!({ "type": "passed", "subscription": id, "at": at });
    async fn seq(socket: &mut Socket) -> i64 {
        let heard = next(socket).await;
        heard["event"]["seq"]
            .as_i64()
            .unwrap_or_else(|| panic!("{heard}"))
    }

    // Caught up, it is told so after the one event it hears.
    say(&mut asks, follow(1, first - 1, true)).await;
    assert_eq!(next(&mut asks).await["ok"]["subscription"], 1);
    assert_eq!(seq(&mut asks).await, first);
    assert_eq!(next(&mut asks).await, passed(1, head));
    say(&mut strict, follow(2, first - 1, false)).await;
    assert_eq!(next(&mut strict).await["ok"]["subscription"], 2);
    assert_eq!(seq(&mut strict).await, first);

    // Live, a thousand events of the log on, after the event it hears
    // among them and before the next.
    many(600).await.unwrap();
    add(&kernel, by, &project, "among").await.unwrap();
    many(400).await.unwrap();
    add(&kernel, by, &project, "next").await.unwrap();
    assert_eq!(seq(&mut asks).await, head + 601);
    assert_eq!(next(&mut asks).await, passed(1, head + 1_000));
    assert_eq!(seq(&mut asks).await, head + 1_002);
    // One that did not ask hears the events alone, past 2,500 it does not
    // hear.
    assert_eq!(seq(&mut strict).await, head + 601);
    assert_eq!(seq(&mut strict).await, head + 1_002);

    // Following on from where it was told it stands, it loses nothing.
    say(&mut asks, follow(3, head + 1_000, true)).await;
    assert_eq!(next(&mut asks).await["ok"]["subscription"], 3);
    assert_eq!(seq(&mut asks).await, head + 1_002);
    assert_eq!(next(&mut asks).await, passed(3, head + 1_002));
}

/// The welcome lists each App with its version and API, word for word as
/// here: a client of another build reads this shape (ADR 0082, decision
/// 14; ADR 0124, decision 3).
#[tokio::test]
async fn the_welcome_lists_the_apps() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let app = |id: &str, version: &str| App {
        id: id.to_owned(),
        version: version.to_owned(),
        api: 1,
    };
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .apps(vec![app("notes", "0.2.0"), app("clock", "0.1.0")])
        .open()
        .await
        .unwrap();
    let address = serve(&kernel, owner).await;
    let (_, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    assert_eq!(
        welcome["apps"],
        json!([
            { "id": "notes", "version": "0.2.0", "api": 1 },
            { "id": "clock", "version": "0.1.0", "api": 1 },
        ])
    );

    // An engine handed none lists none.
    let bare = open(root.path(), owner, &notes).await;
    let address = serve(&bare, owner).await;
    let (_, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    assert!(welcome.get("apps").is_none(), "{welcome}");
}

#[tokio::test]
async fn a_ping_is_answered_with_a_pong_and_the_host_s_time() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;

    let before = now_ms();
    say(&mut socket, json!({ "type": "ping", "id": 7 })).await;
    let pong = next(&mut socket).await;
    let after = now_ms();
    assert_eq!(pong["type"], "pong");
    assert_eq!(pong["id"], 7, "the ping's own id");
    let time = pong["time"].as_i64().expect("its time, in ms");
    assert!(
        (before..=after).contains(&time),
        "this machine's time, {before} to {after}: {time}"
    );
}

#[tokio::test]
async fn a_session_s_commands_to_one_scope_commit_and_answer_in_the_order_sent() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0, "filter": { "module": "notes" } });
    say(&mut socket, follow).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 1);

    // Sent together, the first the slowest: run as they came, each would
    // commit after those sent after it.
    let commands = [CommandId::new(), CommandId::new(), CommandId::new()];
    let sent = [("one", 300), ("two", 0), ("three", 100)];
    for (id, (command, (text, wait))) in (10..).zip(commands.iter().zip(sent)) {
        say(&mut socket, adding(id, &project, *command, text, wait)).await;
    }
    let (mut answers, mut heard) = (Vec::new(), Vec::new());
    while answers.len() < 3 || heard.len() < 3 {
        let frame = next(&mut socket).await;
        match frame["type"].as_str() {
            Some("result") => answers.push(frame),
            Some("event") => heard.push(frame["event"].clone()),
            _ => panic!("no such frame here: {frame}"),
        }
    }
    let ids: Vec<_> = answers.iter().map(|answer| answer["id"].clone()).collect();
    assert_eq!(ids, [10, 11, 12], "answered in the order sent");
    let texts: Vec<_> = heard.iter().map(|e| e["payload"]["text"].clone()).collect();
    assert_eq!(
        texts,
        ["one", "two", "three"],
        "committed in the order sent"
    );
    for (answer, event) in answers.iter().zip(&heard) {
        assert_eq!(
            answer["at"], event["seq"],
            "at the fact it wrote: a client that heard the log up to `at` heard what it did"
        );
    }

    say(&mut socket, adding(13, &project, commands[1], "two", 0)).await;
    let again = next(&mut socket).await;
    assert_eq!(again["id"], 13);
    assert_eq!(
        (&again["ok"], &again["at"]),
        (&answers[1]["ok"], &answers[1]["at"]),
        "a resend, the same answer at the same place"
    );

    let unfit = json!({
        "type": "call", "id": 14, "method": "notes.add", "project": project.id,
        "command": CommandId::new(), "params": {}
    });
    say(&mut socket, unfit).await;
    let refused = next(&mut socket).await;
    assert_eq!(refused["error"]["code"], "invalid");
    assert!(
        refused.get("at").is_none(),
        "a refusal has no place: {refused}"
    );
    say(&mut socket, stamping(15, &project, "stamp")).await;
    let stamped = next(&mut socket).await;
    assert_eq!(stamped["ok"]["stamp"], 1);
    assert!(
        stamped.get("at").is_none(),
        "nor has one that wrote no fact, so a client waits for none: {stamped}"
    );
    assert_eq!(
        listed(&kernel, owner, &project).await,
        json!(["one", "two", "three"]),
        "the resend wrote nothing again"
    );
}

#[tokio::test]
async fn a_command_that_runs_holds_up_its_own_queue_alone() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let (a, b) = (
        create(&kernel, owner, "A").await,
        create(&kernel, owner, "B").await,
    );
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello.clone()).await;
    let (mut other, _) = connect(address, hello).await;

    let held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &a, "stamp")).await;
    notes.stamp_began.notified().await;
    say(
        &mut socket,
        adding(2, &a, CommandId::new(), "after the stamp", 0),
    )
    .await;
    say(&mut socket, adding(3, &b, CommandId::new(), "in B", 0)).await;
    assert_eq!(
        next(&mut socket).await["id"],
        3,
        "another scope's queue goes on"
    );
    let list = json!({ "type": "call", "id": 4, "method": "notes.list", "project": a.id });
    say(&mut socket, list).await;
    assert_eq!(next(&mut socket).await["id"], 4, "a call waits in no queue");
    say(
        &mut other,
        adding(1, &a, CommandId::new(), "from elsewhere", 0),
    )
    .await;
    assert_eq!(
        next(&mut other).await["id"],
        1,
        "another session's queue goes on"
    );
    let waits = tokio::time::timeout(Duration::from_millis(100), socket.next()).await;
    assert!(waits.is_err(), "the stamp's own queue waits for it");

    drop(held);
    assert_eq!(next(&mut socket).await["id"], 1);
    assert_eq!(
        next(&mut socket).await["id"],
        2,
        "then the one after it runs"
    );
    assert_eq!(
        listed(&kernel, owner, &a).await,
        json!(["from elsewhere", "after the stamp"])
    );
}

#[tokio::test]
async fn a_session_s_calls_that_run_in_order_do_and_wait_for_no_command() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;

    // A command of the same Project runs meanwhile: its queue is another.
    let held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &project, "stamp")).await;
    notes.stamp_began.notified().await;

    // Sent together, the first the slowest: run as they came, each would
    // land after those sent after it. What is typed on another pad waits
    // for none of them.
    let keys = [("l", 300, 1), ("s", 0, 1), ("x", 0, 2), ("\r", 100, 1)];
    for (id, (text, wait, pad)) in (10..).zip(keys) {
        let typing = json!({
            "type": "call", "id": id, "method": "notes.type", "project": project.id,
            "params": { "text": text, "wait": wait, "pad": pad }
        });
        say(&mut socket, typing).await;
    }
    let mut ids = Vec::new();
    for _ in keys {
        ids.push(next(&mut socket).await["id"].clone());
    }
    assert_eq!(
        ids,
        [12, 10, 11, 13],
        "one pad's answered in the order sent, the other's beside them"
    );
    assert_eq!(
        *notes.typed.lock().unwrap(),
        ["x", "l", "s", "\r"],
        "run in the order sent, while the command still runs"
    );
    drop(held);
    assert_eq!(next(&mut socket).await["id"], 1);
}

#[tokio::test]
async fn a_session_past_a_bound_is_refused_busy_naming_it_and_another_is_answered() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello.clone()).await;

    // One command runs and holds its queue; 128 wait behind it, the 129th
    // finds the queue full.
    let _held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &project, "stamp")).await;
    notes.stamp_began.notified().await;
    for id in 2..=130 {
        say(&mut socket, stamping(id, &project, "stamp")).await;
    }
    // 129 calls held; 383 more, each on a pad of its own, make 512.
    for id in 1_000..1_384 {
        let typing = json!({
            "type": "call", "id": id, "method": "notes.type", "project": project.id,
            "params": { "text": "k", "wait": 600_000, "pad": id }
        });
        say(&mut socket, typing).await;
    }
    // Read as they are asked, in batches, so what they replay never fills
    // a small socket's buffers while nothing reads it.
    let mut refused = std::collections::HashMap::new();
    let mut followed = 0;
    let follows: Vec<u64> = (10_000..10_000 + 2_049).collect();
    for batch in follows.chunks(128) {
        for id in batch {
            let follow =
                json!({ "type": "subscribe", "id": id, "project": project.id, "after": 0 });
            say(&mut socket, follow).await;
        }
        let asked = (batch[batch.len() - 1] - 10_000 + 1) as usize;
        // And the two refused above.
        while followed + refused.len() < asked + 2 {
            let said = next(&mut socket).await;
            match said["error"]["code"].as_str() {
                Some(code) => {
                    assert_eq!(code, "busy", "{said}");
                    let words = said["error"]["message"].as_str().unwrap().to_owned();
                    refused.insert(said["id"].as_u64().unwrap(), words);
                }
                None if said["ok"]["subscription"].is_u64() => followed += 1,
                // An event a subscription replays.
                None => {}
            }
        }
    }
    assert_eq!(followed, 2_048);
    let words = |id: u64| refused.get(&id).cloned().unwrap_or_default();
    assert!(words(130).contains("128 commands queued"), "{}", words(130));
    assert!(words(1_383).contains("512 calls"), "{}", words(1_383));
    assert!(
        words(12_048).contains("2048 subscriptions"),
        "{}",
        words(12_048)
    );

    // Another session on the same engine is answered all the while.
    let (mut other, _) = connect(address, hello).await;
    let list = json!({ "type": "call", "id": 1, "method": "notes.list", "project": project.id });
    say(&mut other, list).await;
    assert!(next(&mut other).await["ok"]["items"].is_array());
}

#[tokio::test]
async fn a_session_that_answers_pings_and_says_nothing_for_a_minute_ends_and_the_cli_s_lives_on() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret", "pongs": true });
    let (mut socket, _) = connect(address, hello).await;
    // The CLI's says no `pongs`: it reads only while it waits.
    let cli = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut quiet, _) = connect(address, cli).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0 });
    say(&mut socket, follow).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 1);

    // A client that reads nothing answers no ping: as a phone gone with
    // its connection half open, it says nothing for a minute.
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(61)).await;
    tokio::time::resume();
    // Read at last, it hears only what was said before, and its end.
    loop {
        let heard = tokio::time::timeout(Duration::from_secs(5), socket.next()).await;
        match heard.expect("the engine ended the session") {
            // What it said before, and its pings.
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
            Some(Ok(_)) => continue,
        }
    }
    let list = json!({ "type": "call", "id": 2, "method": "notes.list", "project": project.id });
    say(&mut quiet, list).await;
    assert!(
        next(&mut quiet).await["ok"]["items"].is_array(),
        "the CLI's lives on"
    );
}

#[tokio::test]
async fn a_command_that_runs_on_waits_in_no_queue() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;

    let held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &project, "linger")).await;
    notes.stamp_began.notified().await;
    say(
        &mut socket,
        adding(2, &project, CommandId::new(), "next", 0),
    )
    .await;
    assert_eq!(
        next(&mut socket).await["id"],
        2,
        "the next goes on while it runs"
    );
    drop(held);
    assert_eq!(next(&mut socket).await["id"], 1);
}

#[tokio::test]
async fn a_stream_says_its_pieces_then_that_it_ended() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;

    let count = |id: u64| json!({ "type": "stream", "id": id, "project": project.id, "method": "notes.count", "params": { "to": 3 } });
    let (mut stranger, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "stranger" }),
    )
    .await;
    stranger
        .send(Message::text(count(1).to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut stranger).await["error"]["code"], "forbidden");

    let (mut socket, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    socket
        .send(Message::text(count(7).to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["ok"]["stream"], 7);
    for n in 1..=3 {
        let piece = next(&mut socket).await;
        assert_eq!(piece["type"], "piece");
        assert_eq!(piece["stream"], 7);
        assert_eq!(piece["data"]["n"], n);
    }
    let ended = next(&mut socket).await;
    assert_eq!(ended, json!({ "type": "ended", "stream": 7 }));

    let unknown =
        json!({ "type": "stream", "id": 8, "project": project.id, "method": "notes.nothing" });
    socket
        .send(Message::text(unknown.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["error"]["code"], "invalid");
}

#[tokio::test]
async fn a_subscription_replays_a_long_log_a_page_at_a_time() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    const MANY: usize = 1200;
    for n in 0..MANY {
        add(&kernel, person, &project, &n.to_string())
            .await
            .unwrap();
    }

    let address = serve(&kernel, owner).await;
    let (mut socket, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0, "filter": { "module": "notes" } });
    socket
        .send(Message::text(follow.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["type"], "result");
    let mut seq = 0;
    for n in 0..MANY {
        let frame = next(&mut socket).await;
        assert_eq!(frame["type"], "event", "event {n}");
        assert_eq!(frame["event"]["payload"]["text"], n.to_string());
        let now = frame["event"]["seq"].as_i64().unwrap();
        assert!(now > seq, "in order, none twice");
        seq = now;
    }
    add(&kernel, person, &project, "live").await.unwrap();
    assert_eq!(next(&mut socket).await["event"]["payload"]["text"], "live");
}

#[tokio::test]
async fn a_pass_connects_as_its_agent_and_only_in_its_project() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let (work, other) = (
        create(&kernel, owner, "Work").await,
        create(&kernel, owner, "Other").await,
    );
    let agent = AgentId::new();
    let person = Participant::Person(owner);
    let ask = json!({ "agent": agent });
    let pass = kernel
        .call(person, "notes.pass", Some(work.id), None, ask)
        .await
        .unwrap();
    let address = serve(&kernel, owner).await;

    let (mut socket, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": pass }),
    )
    .await;
    assert_eq!(welcome["type"], "welcome");
    let mut ask = async |frame: Value| {
        socket.send(Message::text(frame.to_string())).await.unwrap();
        next(&mut socket).await
    };
    let add = json!({
        "type": "call", "id": 1, "method": "notes.add", "project": work.id,
        "command": CommandId::new(), "params": { "text": "by its agent" }
    });
    assert!(ask(add).await["ok"]["seq"].is_number());
    let project = kernel.project(work.id).await.unwrap();
    let added = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    assert_eq!(added.last().unwrap().author, Participant::Agent(agent));

    let wall = "An Agent works only in its own Project.";
    let elsewhere = [
        json!({ "type": "call", "id": 2, "method": "notes.list", "project": other.id }),
        json!({ "type": "subscribe", "id": 3, "project": other.id, "after": 0 }),
        json!({ "type": "stream", "id": 4, "project": other.id, "method": "notes.count" }),
        json!({ "type": "call", "id": 10, "method": "projects.sign", "params": { "project": other.id } }),
    ];
    for frame in elsewhere {
        let refused = ask(frame.clone()).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{frame}");
        assert_eq!(refused["error"]["message"], wall, "{frame}");
    }
    // A call that names no Project is in its own.
    let list = ask(json!({ "type": "call", "id": 5, "method": "notes.list" })).await;
    assert_eq!(list["ok"]["items"], json!(["by its agent"]));
    let mine = ask(json!({ "type": "call", "id": 6, "method": "projects.list" })).await;
    assert_eq!(mine["ok"], json!([work]), "it sees only its own Project");
    // Its Person trusts the Project: it manages it as they do (ADR 0162),
    // but never says what is trusted.
    assert!(work.trusted);
    let purge = |id| json!({ "type": "call", "id": id, "method": "notes.purge", "project": work.id, "command": CommandId::new() });
    assert!(ask(purge(7)).await["error"].is_null(), "it manages it");
    let trust = json!({
        "type": "call", "id": 8, "method": "projects.trust", "command": CommandId::new(),
        "params": { "project": work.id, "trusted": false }
    });
    let refused = ask(trust).await;
    assert_eq!(refused["error"]["code"], "forbidden");
    assert_eq!(
        refused["error"]["message"],
        "Only a Person says whether a Project is trusted."
    );
    // Its Person takes the trust back: it manages nothing.
    let untrust = json!({ "project": work.id, "trusted": false });
    let command = Some(CommandId::new());
    let untrusted = kernel.call(person, "projects.trust", None, command, untrust);
    assert_eq!(untrusted.await.unwrap()["trusted"], json!(false));
    let refused = ask(purge(9)).await;
    assert_eq!(
        refused["error"]["code"], "forbidden",
        "nor may it manage it"
    );
}

#[tokio::test]
async fn an_agent_of_a_trusted_project_manages_it_but_widens_no_reach() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let (work, other) = (
        create(&kernel, owner, "Work").await,
        create(&kernel, owner, "Other").await,
    );
    let agent = Caller::agent(AgentId::new(), work.id);
    let projects = async |method: &str, params: Value| {
        let method = format!("projects.{method}");
        let command = Some(CommandId::new());
        (kernel.call(agent.clone(), &method, None, command, params)).await
    };

    // Its own Project's settings are its to change, as its Person's are.
    let pinned = projects("update", json!({ "project": work.id, "pinned": true })).await;
    assert_eq!(pinned.unwrap()["pinned"], json!(true));
    // It makes a Project, which is not trusted until its Person says so,
    // and may say so itself.
    let made = projects("create", json!({ "name": "Made" })).await.unwrap();
    assert_eq!(made["trusted"], json!(false));
    let plain = json!({ "name": "Plain", "trusted": false });
    assert_eq!(
        projects("create", plain).await.unwrap()["trusted"],
        json!(false)
    );

    // What widens an Agent's reach is the Person's to say.
    let forbidden = |answer: Result<Value, Refusal>| answer.unwrap_err().code == Code::Forbidden;
    let trusting = json!({ "name": "Trusting", "trusted": true });
    assert!(forbidden(projects("create", trusting).await));
    let folder = root.path().join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();
    let adding = json!({ "folder": folder, "trusted": true });
    assert!(forbidden(projects("add", adding).await));
    let seeing = json!({ "project": work.id, "sees_others": true });
    assert!(forbidden(projects("update", seeing).await));

    // Another Project is past its wall still (ADR 0162, plan step 2): by
    // its ID, by its folder, and in what a folder is said to be.
    let renamed = json!({ "project": other.id, "name": "Mine" });
    assert!(forbidden(projects("update", renamed).await));
    let removed = json!({ "project": other.id });
    assert!(forbidden(projects("remove", removed).await));
    assert!(kernel.project(other.id).await.is_ok());
    let theirs = json!({ "folder": other.folder });
    assert!(forbidden(projects("add", theirs.clone()).await));
    let looked = projects("foreign", theirs).await.unwrap();
    assert_eq!(looked.get("project"), None, "{looked}");
    let mine = projects("foreign", json!({ "folder": work.folder })).await;
    assert_eq!(mine.unwrap()["project"], json!(work.id));
}

/// A pass made for a Thread's session names that Thread to the module a
/// call or a command under it reaches; a pass made for none, and the
/// owner, name none. What the caller sends never names it.
#[tokio::test]
async fn a_call_under_a_sessions_pass_names_its_thread_and_the_owners_none() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let person = Participant::Person(owner);
    let pass = async |ask: Value| {
        let pass = kernel.call(person, "notes.pass", Some(work.id), None, ask);
        pass.await.unwrap()
    };
    let session = pass(json!({ "agent": agent, "thread": thread })).await;
    let process = pass(json!({ "agent": agent })).await;
    let address = serve(&kernel, owner).await;
    // A call and a command ask, each sending a Thread of its own, which
    // the kernel never reads.
    let whose = async |token: Value| {
        let hello = json!({ "type": "hello", "protocol": 1, "token": token });
        let (mut socket, welcome) = connect(address, hello).await;
        assert_eq!(welcome["type"], "welcome");
        let mut named = Vec::new();
        let asks = [
            ("notes.whose", None),
            ("notes.stamp", Some(CommandId::new())),
        ];
        for (id, (method, command)) in (1..).zip(asks) {
            let ask = json!({
                "type": "call", "id": id, "method": method, "project": work.id,
                "command": command, "thread": Uuid::now_v7(),
                "params": { "thread": Uuid::now_v7() }
            });
            socket.send(Message::text(ask.to_string())).await.unwrap();
            let answer = next(&mut socket).await;
            assert!(answer["error"].is_null(), "{answer}");
            named.push(answer["ok"]["thread"].clone());
        }
        named
    };
    assert_eq!(whose(session).await, vec![json!(thread); 2]);
    let none = vec![Value::Null; 2];
    assert_eq!(whose(process).await, none, "a process's names none");
    assert_eq!(whose(json!("secret")).await, none, "nor the owner");
}

#[tokio::test]
async fn a_pass_outlives_a_restart_until_its_session_ends_or_it_expires() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let passes = dir.path().join("state").join("passes.sqlite3");
    let open = |notes: &Notes| {
        Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
            .module(notes.clone())
            .passes(passes.clone())
            .open()
    };
    let notes = Notes::default();
    let kernel = open(&notes).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let issue = async |kernel: &Kernel, thread: Option<Uuid>| {
        let ask = json!({ "agent": agent, "thread": thread });
        let pass = kernel.call(person, "notes.pass", Some(work.id), None, ask);
        pass.await.unwrap().as_str().unwrap().to_owned()
    };
    let in_thread = Caller::agent(agent, work.id).in_thread(thread);
    let going_on = issue(&kernel, Some(thread)).await;
    let ended = issue(&kernel, Some(thread)).await;
    // The second session ends: its pass is revoked as it lets go of it.
    drop(notes.passes.lock().unwrap().remove(1));
    assert_eq!(kernel.caller(&going_on), Some(in_thread.clone()));
    assert_eq!(kernel.caller(&ended), None);

    // The engine stops, and what held the passes goes with it: the next
    // engine takes the pass of the session that goes on, through its API
    // too, and never the one revoked.
    kernel.stopping();
    let_go(kernel, &dir.path().join("data"), &[]).await;
    notes.passes.lock().unwrap().clear();
    let kernel = open(&Notes::default()).await.unwrap();
    assert_eq!(kernel.caller(&going_on), Some(in_thread), "with its Thread");
    assert_eq!(kernel.caller(&ended), None);
    let address = serve(&kernel, owner).await;
    let hello = |token: &str| json!({ "type": "hello", "protocol": 1, "token": token });
    assert_eq!(
        connect(address, hello(&going_on)).await.1["type"],
        "welcome"
    );
    assert_eq!(connect(address, hello(&ended)).await.1["type"], "goodbye");

    // No session of this engine holds it: its term over, it expires. The
    // term is ended in the store, not waited for, as a short one ends
    // before a slow machine has the engine open again; that it lasts a
    // whole term, whatever uses it, `passes.rs` tests.
    rusqlite::Connection::open(&passes)
        .unwrap()
        .execute("UPDATE passes SET expires_at = 0", [])
        .unwrap();
    assert_eq!(kernel.caller(&going_on), None);
    assert_eq!(
        connect(address, hello(&going_on)).await.1["type"],
        "goodbye"
    );

    // A Project removed takes its passes with it, held or not.
    let held = issue(&kernel, None).await;
    assert!(kernel.caller(&held).is_some());
    let remove = json!({ "project": work.id });
    let removed = kernel.call(
        person,
        "projects.remove",
        None,
        Some(CommandId::new()),
        remove,
    );
    removed.await.unwrap();
    assert_eq!(kernel.caller(&held), None);
}

#[tokio::test]
async fn a_module_asks_the_window_and_only_the_owners_window_answers() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let agent = AgentId::new();
    let person = Participant::Person(owner);
    let pass = kernel
        .call(
            person,
            "notes.pass",
            Some(work.id),
            None,
            json!({ "agent": agent }),
        )
        .await
        .unwrap();
    let address = serve(&kernel, owner).await;
    let hello = |token: &Value| json!({ "type": "hello", "protocol": 1, "token": token });
    let (mut by_agent, _) = connect(address, hello(&pass)).await;
    let (mut window, _) = connect(address, hello(&json!("secret"))).await;
    async fn say(socket: &mut Socket, frame: Value) {
        socket.send(Message::text(frame.to_string())).await.unwrap();
    }

    let show = |id: u64| json!({ "type": "call", "id": id, "method": "notes.show", "params": { "text": "hi" } });
    say(&mut by_agent, show(1)).await;
    let refused = next(&mut by_agent).await;
    assert_eq!(refused["error"]["code"], "conflict");
    assert_eq!(refused["error"]["message"], "Banda's window is not open.");

    let requests = |id: u64| json!({ "type": "stream", "id": id, "method": "window.requests" });
    let answer = |id: u64, request: &Value| {
        json!({
            "type": "call", "id": id, "method": "window.answer",
            "params": { "request": request, "ok": { "shown": true } }
        })
    };
    say(&mut by_agent, requests(2)).await;
    assert_eq!(next(&mut by_agent).await["error"]["code"], "forbidden");
    say(&mut by_agent, answer(3, &json!(0))).await;
    assert_eq!(next(&mut by_agent).await["error"]["code"], "forbidden");

    say(&mut window, requests(1)).await;
    assert_eq!(next(&mut window).await["ok"]["stream"], 1);
    say(&mut by_agent, show(4)).await;
    let piece = next(&mut window).await;
    assert_eq!(piece["type"], "piece");
    let asked = &piece["data"];
    assert_eq!(asked["method"], "notes.show");
    assert_eq!(asked["project"], json!(work.id));
    assert_eq!(asked["by"], json!(Participant::Agent(agent)));
    assert_eq!(asked["params"], json!({ "text": "hi" }));
    say(&mut window, answer(2, &asked["id"])).await;
    assert_eq!(next(&mut window).await["ok"], Value::Null);
    let shown = next(&mut by_agent).await;
    assert_eq!(shown["id"], 4);
    assert_eq!(shown["ok"], json!({ "shown": true }));
}

#[tokio::test]
async fn a_module_of_the_machine_names_no_project_and_keeps_its_own_log() {
    let dir = tempfile::tempdir().unwrap();
    own_top(dir.path());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let open = || {
        Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
            .module(Notes::default())
            .module(Desk)
            .machine(dir.path().join("state").join("machine"))
            .open()
    };
    let kernel = open().await.unwrap();
    let machine = kernel.machine().unwrap();
    let work = create(&kernel, owner, "Work").await;

    // Its methods name no Project, and a command runs once.
    let command = Some(CommandId::new());
    let terminal = json!({ "kind": "terminal" });
    for _ in 0..2 {
        let call = kernel.call(person, "desk.open", None, command, terminal.clone());
        call.await.unwrap();
    }
    let list = kernel.call(person, "desk.list", None, None, Value::Null);
    assert_eq!(list.await.unwrap(), json!(["terminal"]));

    // It is no Project: a Project's ID is refused to it, and its ID to a
    // Project's module, and the Projects' list leaves it out.
    let in_work = kernel.call(person, "desk.list", Some(work.id), None, Value::Null);
    assert_eq!(in_work.await.unwrap_err().code, Code::Invalid);
    let notes = kernel.call(person, "notes.list", Some(machine), None, Value::Null);
    assert_eq!(notes.await.unwrap_err().code, Code::NotFound);
    assert!(
        kernel
            .projects()
            .await
            .iter()
            .all(|project| project.id != machine)
    );

    // Its log is followed as a Project's is: the kernel's own facts, of
    // its first member (ADR 0179) and of the Project made, are in it, and
    // the module's.
    let log = kernel.follow(person, machine).await.unwrap();
    let events = log.events_after(0, Default::default(), 100).await.unwrap();
    let kinds: Vec<_> = (events.iter())
        .map(|e| (e.module.as_str(), e.kind.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("members", "changed"),
            ("projects", "changed"),
            ("desk", "opened")
        ]
    );

    // An Agent's pass is for its Project: the machine is past its wall,
    // but for what its module says passes reach.
    let agent = Caller::agent(AgentId::new(), work.id);
    let by_agent = kernel.call(agent.clone(), "desk.list", None, None, Value::Null);
    assert_eq!(by_agent.await.unwrap_err().code, Code::Forbidden);
    let reached = kernel.call(agent.clone(), "desk.kinds", None, None, Value::Null);
    assert_eq!(reached.await.unwrap(), json!(["terminal"]));
    // Its Project is trusted, and still the machine is not its to manage
    // (ADR 0162).
    assert!(work.trusted);
    let wipe = kernel.call(
        agent.clone(),
        "desk.wipe",
        None,
        Some(CommandId::new()),
        Value::Null,
    );
    assert_eq!(wipe.await.unwrap_err().code, Code::Forbidden);

    // What only a program on this machine calls, as the window's main: a
    // device at the door, as the page, is refused it, and so is an Agent,
    // though its module lets passes reach it.
    let here = kernel.call(person, "desk.seed", None, None, Value::Null);
    assert_eq!(here.await.unwrap(), Value::Null);
    let page = Caller::from(person).on(DeviceId::new());
    let page = kernel.call(page, "desk.seed", None, None, Value::Null);
    let refused = page.await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(
        refused.message,
        "Only a program on this machine calls desk.seed, as its window's main does."
    );
    let by_agent = kernel.call(agent, "desk.seed", None, None, Value::Null);
    assert_eq!(by_agent.await.unwrap_err().message, refused.message);

    // After a restart, it is the same machine, with what it kept.
    drop(log);
    let machine_folder = dir.path().join("state").join("machine");
    let_go(kernel, &dir.path().join("data"), &[&machine_folder]).await;
    let kernel = open().await.unwrap();
    assert_eq!(kernel.machine(), Some(machine));
    let list = kernel.call(person, "desk.list", None, None, Value::Null);
    assert_eq!(list.await.unwrap(), json!(["terminal"]));
}

#[tokio::test]
async fn a_module_of_a_project_hears_the_machine_until_its_project_closes() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let hears = Hears::default();
    let listens = Hears {
        machine: true,
        ..Hears::default()
    };
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(Desk)
        .module(hears.clone())
        .module(listens.clone())
        .machine(dir.path().join("machine"))
        .open()
        .await
        .unwrap();
    let work = create(&kernel, owner, "Work").await;
    let module = hears.projects.lock().unwrap()[0].clone();
    let machine = listens.projects.lock().unwrap()[0].clone();
    let open_pane = |kind: &str| {
        let params = json!({ "kind": kind });
        kernel.call(person, "desk.open", None, Some(CommandId::new()), params)
    };
    let short = Duration::from_millis(50);

    // A new listener hears from now on, and what it writes goes in its
    // own Project, never in the machine's log.
    open_pane("before").await.unwrap();
    let filter = EventFilter {
        module: Some("desk".into()),
        kinds: Some(vec!["opened".into()]),
        ..EventFilter::default()
    };
    let heard = module.listen_to_machine("panes", filter.clone()).await;
    let mut heard = heard.unwrap().unwrap();
    assert_eq!(heard.project().map(|own| own.id()), Some(work.id));
    open_pane("terminal").await.unwrap();
    assert!(!machine.reacted(short).await, "the machine waits for it");
    let event = heard.next().await.unwrap().unwrap();
    assert_eq!(event.payload["kind"], "terminal");
    let next = tokio::spawn(async move { heard.next().await });
    assert!(machine.reacted(Duration::from_secs(5)).await);
    let places = || -> i64 {
        let machine = rusqlite::Connection::open(dir.path().join("machine/project.sqlite3"));
        let listener = format!("hears.panes@{}", work.id);
        let count = "SELECT count(*) FROM kernel_cursors WHERE listener = ?1";
        let machine = machine.unwrap();
        machine
            .query_row(count, [listener], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(places(), 1, "its place is kept in the machine's store");

    // Its Project removed and closed, it hears no more, and its place goes.
    drop(module);
    hears.projects.lock().unwrap().clear();
    let remove = json!({ "project": work.id });
    let removed = kernel.call(
        person,
        "projects.remove",
        None,
        Some(CommandId::new()),
        remove,
    );
    removed.await.unwrap();
    assert_eq!(places(), 0);
    let ended = tokio::time::timeout(Duration::from_secs(5), next).await;
    assert!(ended.unwrap().unwrap().unwrap().is_none());
    open_pane("after").await.unwrap();
    assert!(machine.reacted(short).await);

    // A module of the machine has no machine to hear but its own log.
    let own = machine.listen_to_machine("panes", filter).await;
    assert!(own.unwrap().is_none());
}

/// A module of the machine counts what every Project's log took, only as
/// numbers: what the usage summary is made of (ADR 0039, step 5).
#[tokio::test]
async fn a_module_of_the_machine_counts_every_projects_events() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let listens = Hears {
        machine: true,
        ..Hears::default()
    };
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .module(listens.clone())
        .machine(dir.path().join("machine"))
        .open()
        .await
        .unwrap();
    let machine = listens.projects.lock().unwrap()[0].clone();
    assert_eq!(machine.projects().await, Some(0));
    let (work, home) = (
        create(&kernel, owner, "Work").await,
        create(&kernel, owner, "Home").await,
    );
    let from = banda_kernel::now_ms();
    for (project, text) in [(&work, "a"), (&work, "b"), (&home, "a")] {
        add(&kernel, person, project, text).await.unwrap();
    }
    let to = banda_kernel::now_ms() + 1;
    let tally = |by: Option<&str>, from, to| banda_kernel::Tally {
        module: "notes".into(),
        kind: "added".into(),
        by: by.map(str::to_owned),
        from,
        to,
    };

    assert_eq!(machine.projects().await, Some(2));
    let all = machine.tally(tally(None, from, to)).await.unwrap().unwrap();
    assert_eq!(all, [("".to_owned(), 3)].into());
    let by = machine
        .tally(tally(Some("text"), from, to))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(by, [("a".to_owned(), 2), ("b".to_owned(), 1)].into());
    // Only what the log took in that time.
    let later = machine
        .tally(tally(None, to, to + 1000))
        .await
        .unwrap()
        .unwrap();
    assert!(later.is_empty());
    // By a plain field only.
    assert!(machine.tally(tally(Some("$.x"), from, to)).await.is_err());
    // Only the facts its manifest declares: another kind is refused.
    let undeclared = banda_kernel::Tally {
        kind: "noted".into(),
        ..tally(None, from, to)
    };
    assert!(refused(machine.tally(undeclared).await, Code::Forbidden));

    // A module of a Project counts nothing beyond its wall.
    let module = hears.projects.lock().unwrap()[0].clone();
    assert_eq!(module.projects().await, None);
    assert!(module.tally(tally(None, from, to)).await.unwrap().is_none());
}

#[tokio::test]
async fn a_module_of_the_machine_needs_the_machines_folder() {
    let dir = tempfile::tempdir().unwrap();
    let opened = Kernel::builder(dir.path(), dir.path().join(".data"), PersonId::new())
        .module(Desk)
        .open()
        .await;
    assert!(opened.is_err());
}
