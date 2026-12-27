use super::*;

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_moves_to_another_account_and_keeps_its_session() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, (session, on_a)) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    switch("claude-b").await.unwrap();
    assert_eq!(world.thread(&thread).await.thread.harness, "claude-b");
    let (_, (again, on_b)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(on_a, on_b, "another account's process");
    assert_eq!(session, again, "the same session");

    // Back on the first account, whose process still runs: it lets go of
    // what it knew, and goes on with the session as it is now.
    switch("claude-a").await.unwrap();
    let (_, (back, _)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(session, back);
    switch("claude-a").await.unwrap();
    let switched = world.events_of(&thread, "thread.switched").await;
    let moves: Vec<_> = switched
        .iter()
        .map(|e| (e["was"].as_str().unwrap(), e["harness"].as_str().unwrap()))
        .collect();
    assert_eq!(
        moves,
        [("claude-a", "claude-b"), ("claude-b", "claude-a")],
        "the same account again writes nothing"
    );

    let params = json!({ "thread": thread, "harness": "claude-b" });
    let by_agent = world.call(world.agent(), "agents.switch", params).await;
    assert!(by_agent.is_err(), "only a Person moves a Task");
    assert!(switch("gone").await.is_err(), "an entry the list has not");
}

/// A member's own account runs their Tasks alone (ADR 0179, decision
/// 18): a Task of another Person is not moved onto it nor started there,
/// and one of its own Person's moves there and works.
#[cfg(unix)]
#[tokio::test]
async fn a_members_own_account_runs_their_tasks_alone() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let owner = PersonId::new();
    let mut entries = claude_entries(&cli, &["claude-a", "anns", "mine"], Some("claude"));
    (entries[1].person, entries[2].person) = (Some(PersonId::new()), Some(owner));
    let kernel = World::open_with(root.path(), owner, Agents::new(Harnesses::new(entries))).await;
    let world = World::in_a_project(kernel, owner, "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    let refused = switch("anns").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.contains("another Person's own account"));
    assert_eq!(world.thread(&thread).await.thread.harness, "claude-a");
    switch("mine").await.unwrap();
    ask_session(&world, Some(&thread)).await;
    assert_eq!(world.thread(&thread).await.thread.harness, "mine");

    // Nor does a new Task start on it, nor a run aside.
    let send = json!({ "harness": "anns", "text": "hello" });
    let refused = world.call(world.person(), "agents.send", send).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let write = json!({ "harness": "anns", "prompt": "hello" });
    let refused = world.writing(write).await.err().unwrap();
    assert_eq!(refused.code, Code::Forbidden);
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_moves_to_another_harness_with_its_history_and_back_to_its_own_session() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, (on_claude, _)) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    // To another Harness: a session of its own, which reads the history.
    switch("other").await.unwrap();
    let (on_other, read) = ask_read(&world, &thread).await;
    assert_ne!(on_other, on_claude, "a session of its own");
    assert!(read.contains("ran on claude-a until now"), "{read}");
    assert!(read.contains("[Person] which session\n"), "{read}");
    assert!(
        read.contains(&format!("[Agent] Session {on_claude}")),
        "{read}"
    );
    assert!(read.ends_with("</history>\n\nwhat did you read"), "{read}");
    // Its next turn goes on in that session, and reads nothing more.
    let (again, read) = ask_read(&world, &thread).await;
    assert_eq!(again, on_other);
    assert_eq!(read, "what did you read");

    // Back: Claude Code goes on with its own session, and reads only what
    // it missed.
    switch("claude-b").await.unwrap();
    let (back, read) = ask_read(&world, &thread).await;
    assert_eq!(back, on_claude, "its own session again");
    assert!(read.contains("ran on other since your last turn"), "{read}");
    // The two turns on the other Harness, and nothing from before them.
    assert!(
        read.contains("<missed>\n[Person] what did you read\n"),
        "only what it missed: {read}"
    );

    let view = world.thread(&thread).await;
    let moved: Vec<_> = texts(&view)
        .into_iter()
        .filter(|text| text.starts_with("moved: "))
        .collect();
    assert_eq!(moved.len(), 2, "{moved:?}");
    assert!(
        moved[0].starts_with("moved: claude-a → other Handoff"),
        "{moved:?}"
    );
    assert!(
        moved[1].starts_with("moved: other → claude-b Back"),
        "{moved:?}"
    );
}

// Back to a session its Harness lost: what it missed comes once, and that
// it started afresh once, after it (#4236).
#[cfg(unix)]
#[tokio::test]
async fn a_thread_back_to_a_session_its_harness_lost_reads_what_it_missed_once() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let mut entries = claude_entries(&cli, &["claude-a", "claude-b"], None);
    (entries[1].env).insert("FAKE_AGENT_FORGETS".to_owned(), "1".to_owned());
    let agents = Agents::new(Harnesses::new(entries));
    let world = World::new_on(root.path(), agents, "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };
    let afresh = "Your session started afresh: ";

    // A session of its own, handed the history: none lost.
    switch("other").await.unwrap();
    let (_, read) = ask_read(&world, &thread).await;
    assert!(read.contains("</history>"), "{read}");
    assert!(!read.contains(afresh), "{read}");

    // Back to Claude Code, whose account cannot pick the session up.
    switch("claude-b").await.unwrap();
    let (_, read) = ask_read(&world, &thread).await;
    let once = |said: &str| read.matches(said).count() == 1;
    assert!(once("ran on other since your last turn"), "{read}");
    assert!(once("<missed>"), "{read}");
    assert!(once(afresh), "{read}");
    let afresh_at = read.find(afresh).unwrap();
    assert!(read.find("</missed>").unwrap() < afresh_at, "{read}");
    assert!(read.ends_with("\n\nwhat did you read"), "{read}");
    // It goes on in the new session, and reads nothing more.
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(read, "what did you read");
}

// A failed first request must not consume the history the new Harness
// has not read yet.
#[cfg(unix)]
#[tokio::test]
async fn a_handoff_keeps_its_history_until_a_prompt_succeeds() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    world
        .call(
            world.person(),
            "agents.switch",
            json!({ "thread": thread, "harness": "other" }),
        )
        .await
        .unwrap();
    let sent = world.send(Some(&thread), "flaky what did you read").await;
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
    let retry = world
        .call(
            world.person(),
            "agents.retry",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            matches!(
                state(v, &retry["turn"]),
                Some(TurnState::Done | TurnState::Failed)
            )
        })
        .await;
    assert_eq!(
        state(&view, &retry["turn"]),
        Some(TurnState::Done),
        "the same prompt, including its history, is tried again"
    );
    assert!(last_reply(&view).contains("[Person] which session"));
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(
        read, "what did you read",
        "a successful handoff is sent only once"
    );
}

// Slash commands retain their meaning and leave the history for a
// message that the new Harness actually reads.
#[cfg(unix)]
#[tokio::test]
async fn a_handoff_waits_through_a_slash_command() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    world
        .call(
            world.person(),
            "agents.switch",
            json!({ "thread": thread, "harness": "other" }),
        )
        .await
        .unwrap();
    let (_, view) = world.finish(Some(&thread), "/compact").await;
    assert_eq!(last_reply(&view), "message: You said: /compact");
    let (_, read) = ask_read(&world, &thread).await;
    assert!(read.contains("[Person] which session"), "{read}");
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view)
            .iter()
            .filter(|text| text.starts_with("moved:"))
            .count(),
        1,
        "one divider per move"
    );
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_codex_thread_moves_to_another_account_and_forgets_only_its_reasoning() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let agents = two_codex_accounts(root.path(), &cli);
    let world = World::new_on(root.path(), agents, "codex").await;
    let (thread, (session, on_codex)) = ask_session(&world, None).await;
    // Codex's rollout of the session, as the first account wrote it.
    let day = root.path().join("codex/sessions/2026/11/09");
    std::fs::create_dir_all(&day).unwrap();
    let rollout = day.join(format!("rollout-2026-11-09T10-00-00-{session}.jsonl"));
    let said = r#"{"type":"response_item","payload":{"type":"message"}}"#;
    let sealed =
        r#"{"type":"response_item","payload":{"type":"reasoning","encrypted_content":"x"}}"#;
    std::fs::write(&rollout, format!("{said}\n{sealed}\n")).unwrap();
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    switch("work").await.unwrap();
    let (_, (again, on_work)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(on_codex, on_work, "another account's process");
    assert_eq!(session, again, "the same session");
    let sessions = std::fs::read_link(root.path().join("work/sessions")).unwrap();
    assert_eq!(
        sessions,
        root.path().join("codex/sessions"),
        "a shadow home"
    );
    let left = std::fs::read_to_string(&rollout).unwrap();
    assert_eq!(
        left,
        format!("{said}\n"),
        "the first account's reasoning is gone"
    );

    // A turn on the account it is on keeps what that account wrote.
    std::fs::write(&rollout, format!("{said}\n{sealed}\n")).unwrap();
    ask_session(&world, Some(&thread)).await;
    assert!(
        std::fs::read_to_string(&rollout)
            .unwrap()
            .contains("reasoning")
    );
}

/// Banda's own Claude Code entry, with the adapters the engine found on
/// its host and a Node to run them on (ADR 0059; ADR 0062, step S1): a
/// Thread's process is the carried adapter on that Node, told where the
/// Project keeps Claude Code's sessions, which the shim in it reads (ADR
/// 0078, decision 3).
// Its Node is a `sh` script.
#[cfg(unix)]
#[tokio::test]
async fn a_threads_process_runs_the_carried_adapter_on_the_node_found_with_the_projects_sessions() {
    use banda_harnesses::carried::{Carried, Node};
    let root = tempfile::tempdir().unwrap();
    let adapters = root.path().join("adapters");
    std::fs::create_dir(&adapters).unwrap();
    // A stand-in of the Node the engine found: it writes how it was
    // started, then runs the fake agent in the adapter's place.
    let (node, told) = (root.path().join("node"), root.path().join("told"));
    let script = format!(
        "#!/bin/sh\nprintf '%s|%s|%s\\n' \"$1\" \"$BANDA_CLAUDE_SESSIONS\" \"$ELECTRON_RUN_AS_NODE\" >> '{}'\nexec '{}'\n",
        told.display(),
        fake_agent().display()
    );
    std::fs::write(&node, script).unwrap();
    std::fs::set_permissions(&node, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let claude = Harness {
        id: "claude".into(),
        name: "Claude Code".into(),
        short: None,
        command: "npx".into(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        cli: None,
        of: None,
        kind: Default::default(),
        person: None,
        url: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: Some("claude-agent-acp.mjs".into()),
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Default::default(),
    };
    let harnesses = Harnesses::new(vec![claude]);
    harnesses.carry(Some(Carried {
        adapters: adapters.clone(),
        node: Node {
            program: node,
            electron: false,
        },
    }));
    let world = World::new_on(root.path(), Agents::new(harnesses), "claude").await;
    ask_session(&world, None).await;

    let told = std::fs::read_to_string(&told).unwrap();
    let file = adapters.join("claude-agent-acp.mjs").display().to_string();
    let sessions = project_data(root.path()).join("sessions").join("claude");
    let thread = format!("{file}|{}|", sessions.display());
    assert!(told.lines().any(|line| line == thread), "{told}");
    assert!(
        told.lines()
            .all(|line| line.starts_with(&format!("{file}|"))),
        "every start runs the carried adapter: {told}"
    );
}

#[tokio::test]
async fn a_turn_a_limit_stopped_goes_on_with_another_account_at_once() {
    let root = tempfile::tempdir().unwrap();
    let other = Harness {
        id: "other".into(),
        name: "Other".into(),
        ..fake_with(&[])
    };
    let agents = Agents::new(Harnesses::new(vec![fake_with(&[]), other]));
    let world = World::new_with(root.path(), agents).await;
    let (sent, _) = failing(&world, "over the limit").await;
    let (thread, turn) = (&sent["task"], &sent["turn"]);
    // Put off till the reset, to go on by itself.
    let until = banda_kernel::now_ms() + 3_600_000;
    let later = json!({ "thread": thread, "resume": true, "until": until });
    (world.call(world.person(), "agents.later", later).await).unwrap();

    let go_on = json!({ "turn": turn, "harness": "other" });
    let by_agent = world
        .call(world.agent(), "agents.go_on", go_on.clone())
        .await;
    assert!(by_agent.is_err(), "only a Person moves a Task");
    (world
        .call(world.person(), "agents.go_on", go_on.clone())
        .await)
        .unwrap();

    // The same words meet the fake agent's limit again: it ran there.
    let view = world
        .until(thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Failed
        })
        .await;
    assert_eq!(view.thread.harness, "other");
    assert_eq!(view.turns[1].harness.as_deref(), Some("other"));
    let later = world.later_of(thread).await.unwrap();
    assert!(later.woke.is_some(), "the move woke it");
    let again = world.call(world.person(), "agents.go_on", go_on).await;
    assert_eq!(again.unwrap(), Value::Null, "it went on already");

    // Another window still has the old card. Its different destination
    // must not change where the Thread is now or wake its new Later.
    world
        .call(
            world.person(),
            "agents.later",
            json!({ "thread": thread, "until": until }),
        )
        .await
        .unwrap();
    // Once the engine said where it stands put off, nothing more is
    // written of it (ADR 0169).
    stands_said(&world, thread).await;
    let before = world.thread(thread).await.at;
    let stale = world
        .call(
            world.person(),
            "agents.go_on",
            json!({ "turn": turn, "harness": "fake" }),
        )
        .await
        .unwrap();
    assert_eq!(stale, Value::Null);
    assert_eq!(
        world.thread(thread).await.at,
        before,
        "a stale card writes nothing"
    );
    assert_eq!(world.thread(thread).await.thread.harness, "other");
    assert!(world.later_of(thread).await.unwrap().woke.is_none());
}

/// A limit of the model it ran stops a Task there alone: its Person picks
/// another, and it goes on in the same session (#5570).
#[tokio::test]
async fn a_turn_a_models_limit_stopped_goes_on_with_another_model_in_its_session() {
    let root = tempfile::tempdir().unwrap();
    let recordings = root.path().join("recordings");
    let agents = Agents::new(Harnesses::new(vec![recorded_fake(&recordings)]));
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = world.finish(None, "hello").await;
    let smart = json!({ "mode": "auto", "options": { "model": "smart", "effort": "high" } });
    world.configure(&task, smart).await;
    let sent = world.send(Some(&task), "smart's limit").await;
    let failed = |view: &ThreadView| state(view, &sent["turn"]) == Some(TurnState::Failed);
    world.until(&task, failed).await;

    let go_on = |model: &str| json!({ "turn": sent["turn"], "harness": "fake", "model": model });
    let ask = |go_on: Value| world.call(world.person(), "agents.go_on", go_on);
    let before = world.thread(&task).await;
    assert!(
        ask(go_on("grand")).await.is_err(),
        "it offers no such model"
    );
    assert_eq!(world.thread(&task).await.settings, before.settings);
    let next = ask(go_on("fast")).await.unwrap();
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &next["turn"]), Some(TurnState::Done));
    let mut settings = before.settings;
    let fast = OptionValue::Choice("fast".into());
    settings.options.insert("model".into(), fast);
    assert_eq!(view.settings, settings, "and nothing else is another");
    // An old card changes nothing.
    assert_eq!(ask(go_on("smart")).await.unwrap(), Value::Null);
    assert_eq!(world.thread(&task).await.settings, settings);

    let frames = sent_lines(&recordings);
    let of = |method: &str| -> Vec<&Value> {
        let its = frames.iter().filter(|frame| frame["method"] == method);
        its.map(|frame| &frame["params"]).collect()
    };
    let prompts = of("session/prompt");
    let session = &prompts[0]["sessionId"];
    assert_eq!(prompts.len(), 3);
    assert!(prompts.iter().all(|prompt| prompt["sessionId"] == *session));
    let models: Vec<_> = of("session/set_config_option")
        .into_iter()
        .filter(|set| set["sessionId"] == *session && set["configId"] == "model")
        .map(|set| set["value"].clone())
        .collect();
    assert_eq!(models, ["smart", "fast"]);
}

#[tokio::test]
async fn removing_an_account_keeps_its_running_turn_then_moves_its_threads() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("harnesses.toml");
    let program = serde_json::to_string(&fake_agent().display().to_string()).unwrap();
    let base = format!(
        "[[harness]]\nid = \"old\"\nname = \"Old\"\ncommand = {program}\n\n[[harness]]\nid = \"next\"\nname = \"Next\"\ncommand = {program}\n"
    );
    std::fs::write(&file, &base).unwrap();
    let choices = Harnesses::load(&file).unwrap();
    let world = World::new_on(root.path(), Agents::new(choices.clone()), "old").await;
    let idle = world.send(None, "hello").await;
    world
        .until(&idle["task"], |v| {
            state(v, &idle["turn"]) == Some(TurnState::Done)
        })
        .await;
    let active = world.send(None, "slow").await;
    world
        .until(&active["task"], |v| {
            texts(v).iter().any(|s| s.contains("message: 0 "))
        })
        .await;
    let saved = base.replace("name = \"Old\"", &format!("name = \"Old\"\nretired = {{ to = \"next\", by = {{ kind = \"person\", id = \"{}\" }} }}", world.owner));
    std::fs::write(&file, saved).unwrap();
    assert!(choices.get("old").is_err());
    assert_eq!(
        world.thread(&active["task"]).await.thread.harness,
        "old",
        "the current Turn keeps its Account"
    );
    world
        .until(&active["task"], |v| v.thread.harness == "next")
        .await;
    world
        .until(&idle["task"], |v| v.thread.harness == "next")
        .await;
    let next = world.send(Some(&active["task"]), "hello again").await;
    let view = world
        .until(&active["task"], |v| {
            state(v, &next["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert!(
        texts(&view).iter().any(|s| s.contains("message: 0 ")),
        "history stays"
    );
    assert_eq!(
        world
            .events_of(&active["task"], "thread.switched")
            .await
            .len(),
        1,
        "repeated checks move once"
    );
}
