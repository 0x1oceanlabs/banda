use super::*;

#[tokio::test]
async fn threads_of_one_agent_run_side_by_side() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // It works on until a file no one writes is there, however long the
    // other takes.
    let slow = world.send(None, "pages 1").await;
    world
        .until(&slow["task"], |v| {
            state(v, &slow["turn"]) == Some(TurnState::Running)
        })
        .await;
    let other = world.send(None, "hello").await;
    world
        .until(&other["task"], |v| {
            state(v, &other["turn"]) == Some(TurnState::Done)
        })
        .await;
    let view = world.thread(&slow["task"]).await;
    assert_eq!(
        state(&view, &slow["turn"]),
        Some(TurnState::Running),
        "the other Task did not wait for the slow one"
    );
}

#[tokio::test]
async fn threads_on_one_harness_share_its_process() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, (first, process)) = ask_session(&world, None).await;
    let (_, (second, same)) = ask_session(&world, None).await;
    assert_ne!(first, second, "each Task has its own session");
    assert_eq!(process, same, "in one process");
}

#[test]
fn a_thread_continues_its_session_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| ask_session(world, None).await,
        async |world, (thread, (session, process))| {
            let (_, (again, other)) = ask_session(world, Some(&thread)).await;
            assert_ne!(process, other, "a new process");
            assert_eq!(session, again, "continues the Task's session");
            let view = world.thread(&thread).await;
            assert!(
                texts(&view).iter().all(|t| !t.starts_with("notice:")),
                "and says nothing about it: {:?}",
                texts(&view)
            );
            assert_eq!(
                slash_commands(&view),
                ["review", "compact", "clear"],
                "a resumed session, which has not said its slash commands, keeps the Task's"
            );
        },
    );
}

#[test]
fn a_harness_that_lost_the_session_starts_afresh_and_says_so() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses_with(&[("FAKE_AGENT_FORGETS", "1")])),
        async |world| ask_session(world, None).await,
        async |world, (thread, (session, _))| {
            let (_, (again, _)) = ask_session(world, Some(&thread)).await;
            assert_ne!(session, again, "a new session");
            let view = world.thread(&thread).await;
            assert!(
                texts(&view)
                    .iter()
                    .any(|t| t.starts_with("moved: fake → fake Same") && t.contains("Afresh")),
                "and the Task says so: {:?}",
                texts(&view)
            );
        },
    );
}

// An Agent whose session was lost knows nothing of it: the first message
// of its new session says so, where it reads what was said and what its
// Task owes, once (#4236).
#[cfg(unix)]
#[test]
fn a_session_lost_is_told_once_where_to_read_what_was_said_and_what_it_owes() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses_with(&[("FAKE_AGENT_FORGETS", "1")])),
        async |world| {
            let (thread, _) = ask_session(world, None).await;
            let agent = Participant::Agent(world.threads().await.threads[0].agent);
            let wait = json!({ "after": "1h", "to": "show Roma the pictures" });
            world.call(agent, "agents.wait", wait).await.unwrap();
            thread
        },
        async |world, thread| {
            let (_, read) = ask_read(world, &thread).await;
            let task = thread.as_str().unwrap();
            let afresh = format!(
                "Your session started afresh: what was said before, read with Banda's `read` \
                 tool, task {task}. It answers the latest page, and `before` with an \
                 answer's `earlier` reads the page before. What your Task still owes, as Banda \
                 keeps it."
            );
            assert!(read.starts_with(&afresh), "{read}");
            assert!(
                read.contains("you meant to: show Roma the pictures."),
                "{read}"
            );
            assert!(read.ends_with(".\n\nwhat did you read"), "{read}");
            // Once: its next message reads only itself.
            let (_, read) = ask_read(world, &thread).await;
            assert_eq!(read, "what did you read");
            // Back to the first turn the new session holds, it starts anew
            // once more, and is told so again (#4733).
            let view = world.thread(&thread).await;
            let rewinds: Vec<_> = view.turns.iter().map(|turn| turn.can.rewind).collect();
            assert_eq!(rewinds, [true, true, true]);
            (world
                .on_turn("agents.rewind", &json!(view.turns[1].id))
                .await)
                .unwrap();
            let (_, read) = ask_read(world, &thread).await;
            assert!(read.starts_with(&afresh), "{read}");
            let said = texts(&world.thread(&thread).await);
            let dividers = said.iter().filter(|text| text.contains("Afresh")).count();
            assert_eq!(dividers, 1, "{said:?}");
            // Back at its first message, the session holds all there is:
            // its Agent is told nothing, nor its divider afresh (#5034).
            let first = world.thread(&thread).await.turns[0].id;
            (world.on_turn("agents.rewind", &json!(first)).await).unwrap();
            let (_, read) = ask_read(world, &thread).await;
            assert_eq!(read, "what did you read");
            let said = texts(&world.thread(&thread).await);
            assert!(!said.iter().any(|text| text.contains("Afresh")), "{said:?}");
        },
    );
}

#[tokio::test]
async fn an_idle_harness_is_let_go_and_its_threads_resume() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let (thread, (session, process)) = ask_session(&world, None).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    let (_, (again, other)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(process, other, "the idle process was let go");
    assert_eq!(session, again, "and the Task resumed its session");
}

/// The `banda` an Agent runs in its shell acts under a pass walled to its
/// Project: its process's, the same through the process's restarts, and
/// a Thread's session's own, new each time it opens, which its request
/// hands Claude Code's adapter for the session's shell. The session's
/// names its Thread; the process's, which every Thread's shell shares,
/// names none (ADR 0083, decision 2).
#[tokio::test]
async fn an_agents_shell_gets_a_pass_walled_to_its_project() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let engine = "ws://127.0.0.1:4000/ws";
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: engine.to_owned(),
        facts: "# Banda",
        named: None,
    };
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    // Idle long enough that the opened session, and with it its pass, is
    // still there when the checks below read it on a loaded machine
    // (#766); the sleep further down outlasts it, to see a restart.
    let agents = (Agents::new(fake).piped(pipe)).idle_after(Duration::from_millis(500));
    let world = World::new_with(root.path(), agents).await;
    let told = || -> Value {
        let told = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        std::fs::remove_file(&shells).unwrap();
        told
    };
    let walled = |variables: &Value| {
        assert_eq!(variables["BANDA_ENGINE"], engine);
        let pass = variables["BANDA_TOKEN"].as_str().expect("a pass");
        let known = world.kernel.caller(pass).and_then(|caller| caller.only);
        let project = known.expect("the engine knows it");
        assert_eq!(project, world.project, "its Project's");
        pass.to_owned()
    };
    let thread_of = |pass: &str| json!(world.kernel.caller(pass).and_then(|caller| caller.subject));

    let (thread, (opened_as, _)) = ask_session(&world, None).await;
    let opened = told();
    let process = walled(&opened["process"]);
    let session = walled(&opened["session"]);
    assert_ne!(session, process, "a Task's session has its own");
    assert_eq!(thread_of(&session), thread, "which names its Task");
    assert_eq!(thread_of(&process), Value::Null, "and the process's none");
    // Its Agent is told Banda's facts, then where its Task is (ADR 0165).
    let prompt = opened["prompt"].as_str().expect("a system prompt");
    let where_ = "# Banda\n\n## Where this Task is\n\nThis Task is in your Person's Project ";
    assert!(prompt.starts_with(where_), "{prompt}");

    // A session aside, as for a title, is no Thread's: its shell has the
    // process's, and it is told nothing of Banda's.
    world.suggest_title(&thread).await.unwrap();
    let aside = told();
    assert_eq!(walled(&aside["process"]), process);
    assert_eq!(aside["session"], Value::Null);
    assert_eq!(aside["prompt"], Value::Null);

    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (_, (resumed_as, _)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(resumed_as, opened_as, "the Task resumed its session");
    let resumed = told();
    assert_eq!(
        walled(&resumed["process"]),
        process,
        "kept through a restart"
    );
    let again = walled(&resumed["session"]);
    assert_ne!(again, session, "a session opened again gets a new one");
    assert_eq!(thread_of(&again), thread, "for the same Task");
    assert_eq!(resumed["prompt"], prompt, "and is told again as it resumes");
}

/// A Harness that takes no system prompt is told nothing as one: its
/// `banda mcp` starts as ever, and says the whole brief (ADR 0165,
/// decision 2).
#[tokio::test]
async fn a_harness_that_takes_no_system_prompt_gets_the_brief_from_banda_mcp() {
    let root = tempfile::tempdir().unwrap();
    let (shells, mcp) = (
        root.path().join("shells.json"),
        root.path().join("mcp.json"),
    );
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let fake = harnesses_with(&[
        ("FAKE_AGENT_SHELLS", shells.to_str().unwrap()),
        ("FAKE_AGENT_MCP", mcp.to_str().unwrap()),
        ("FAKE_AGENT_NO_PROMPT", "1"),
    ]);
    // The Person's words go to it as to any (ADR 0165, decision 4).
    let config = root.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let words = "instructions = \"\"\"\nAnswer in Russian.\n\"\"\"\n";
    std::fs::write(config.join("agents.toml"), words).unwrap();
    let agents = Agents::new(fake).config_in(config).piped(pipe);
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = ask_session(&world, None).await;
    let read = |file: &PathBuf| -> Value {
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    };
    assert_eq!(read(&shells)["prompt"], Value::Null);
    let server = &read(&mcp)[0];
    assert_eq!(server["args"], json!(["mcp"]));
    // Its `banda mcp` says them after the brief, with where its Task is.
    fn task_words(server: &Value) -> &str {
        let env = server["env"].as_array().unwrap();
        let told = env
            .iter()
            .find(|v| v["name"] == "BANDA_TOLD")
            .expect("told");
        told["value"].as_str().unwrap()
    }
    let told = task_words(server);
    assert!(told.starts_with("## Where this Task is\n\n"), "{told}");
    assert!(told.ends_with("\n## Your Person's words\n\nAnswer in Russian.\n"));
    // Its details name what it was told, and how, and keep the whole of
    // it, Banda's facts first (ADR 0165, decision 6).
    let view = (world.call(world.person(), "agents.task", json!({ "thread": task })))
        .await
        .unwrap();
    // One entry, or a page: not both (P4-1a-2).
    let entry = &view["items"][0]["id"];
    let both = json!({ "thread": task, "entry": entry, "latest": 5 });
    let refused = world.call(world.person(), "agents.task", both).await;
    assert!(refused.unwrap_err().message.contains("give one"));
    let given = &view["told"];
    assert_eq!(given["prompted"], false, "{given}");
    assert_eq!(given["words"], "Answer in Russian.".len(), "{given}");
    assert_eq!(given["project"], 0, "a Project that says none: {given}");
    assert!(given["at"].as_i64().unwrap() > 0, "{given}");
    let whole = (world.call(world.person(), "agents.told", json!({ "thread": task })))
        .await
        .unwrap();
    assert_eq!(whole, json!(format!("# Banda\n\n{told}")));
    let none = json!({ "thread": banda_agents::model::ThreadId::new() });
    // Of none, or before one opened, there is nothing to read.
    let refused = world.call(world.person(), "agents.told", none).await;
    assert_eq!(refused.unwrap_err().code, Code::NotFound);
    // And how its Agent signs what it publishes, until the file says not.
    assert!(told.contains("Made in [Banda](https://banda.so)"), "{told}");
    assert!(told.contains("Co-Authored-By: Banda"), "{told}");
    let unsigned = "signature = false\nco-author = false\n";
    std::fs::write(root.path().join("config/agents.toml"), unsigned).unwrap();
    std::fs::remove_file(&mcp).unwrap();
    ask_session(&world, None).await;
    let server = &read(&mcp)[0];
    let told = task_words(server);
    assert!(!told.contains("delegate in the background"), "{told}");
    assert!(
        !told.contains("Made in") && !told.contains("Co-Authored-By"),
        "{told}"
    );

    std::fs::remove_file(&mcp).unwrap();
    // An Arc gets the same delegation rule through MCP alone.
    let params = json!({ "harness": world.harness, "text": "investigate", "arc": {} });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    world.until(&sent["task"], settled(1)).await;
    let server = &read(&mcp)[0];
    let told = task_words(server);
    assert!(told.contains("delegate in the background"), "{told}");
}

/// A Harness that takes a system prompt reads its Person's words in it,
/// after Banda's facts and where its Task is, then theirs for its Project
/// (ADR 0165, decisions 4 and 5).
#[tokio::test]
async fn the_persons_words_follow_banda_s_facts_in_the_system_prompt() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let config = root.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let words = "instructions = \"Answer in Russian.\"\n";
    std::fs::write(config.join("agents.toml"), words).unwrap();
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    let agents = Agents::new(fake).config_in(config.clone()).piped(pipe);
    let world = World::new_with(root.path(), agents).await;
    // Theirs for its Project come after (ADR 0165, decision 5).
    let set = json!({ "project": world.project, "instructions": "Never push to main." });
    (world.kernel)
        .call(
            world.person(),
            "projects.update",
            None,
            Some(CommandId::new()),
            set,
        )
        .await
        .unwrap();
    let prompt = || async {
        ask_session(&world, None).await;
        let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        std::fs::remove_file(&shells).unwrap();
        told["prompt"].as_str().expect("a system prompt").to_owned()
    };
    let told = prompt().await;
    assert!(
        told.starts_with("# Banda\n\n## Where this Task is\n\n"),
        "{told}"
    );
    assert!(told.ends_with(
        "\n## Your Person's words\n\nAnswer in Russian.\n\n\
         ## Your Person's words for this Project\n\nNever push to main.\n"
    ));
    // How its Agent signs what it publishes is there too, until the file
    // says not.
    assert!(told.contains("Made in [Banda](https://banda.so)"), "{told}");
    assert!(
        told.contains("Co-Authored-By: Banda <noreply@banda.so>"),
        "{told}"
    );
    std::fs::write(config.join("agents.toml"), "signature = false\n").unwrap();
    let told = prompt().await;
    assert!(
        !told.contains("Made in") && told.contains("Co-Authored-By"),
        "{told}"
    );
    std::fs::write(config.join("agents.toml"), "co-author = false\n").unwrap();
    let told = prompt().await;
    assert!(
        told.contains("Made in") && !told.contains("Co-Authored-By"),
        "{told}"
    );
}

/// The words a restored Project came with are in no Agent's prompt until its
/// Person, shown them, says so with its trust: trusted already and started
/// again too (ADR 0165, decision 5).
#[test]
fn the_words_a_restored_project_came_with_wait_outside_the_prompt() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let shells = root.join("shells.json");
    let agents = || {
        Agents::new(harnesses_with(&[(
            "FAKE_AGENT_SHELLS",
            shells.to_str().unwrap(),
        )]))
        .piped(Pipe {
            program: PathBuf::from("/bin/banda"),
            engine: "ws://127.0.0.1:4000/ws".to_owned(),
            facts: "# Banda",
            named: None,
        })
    };
    let told = async |world: &World| {
        ask_session(world, None).await;
        let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        std::fs::remove_file(&shells).unwrap();
        let prompt = told["prompt"].as_str().expect("a system prompt");
        prompt.contains("Never push to main.")
    };
    let say = async |world: &World, method: &str, said: Value| {
        let command = Some(CommandId::new());
        let said = (world.kernel).call(world.person(), method, None, command, said);
        said.await.unwrap();
    };
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let (owner, copy) = runtime().block_on(async {
        let world = World::new_with(root, agents().config_in(tells_all(root))).await;
        let words = json!({ "project": world.project, "instructions": "Never push to main." });
        say(&world, "projects.update", words).await;
        assert!(told(&world).await);
        let copy = world.restored_beside(root).await;
        assert!(!told(&copy).await);
        assert!(told(&world).await, "its own are as they were");
        // Its Person's own word is read with no trust, by a session that
        // opens since: one that runs keeps what it was given (ADR 0165,
        // decision 2).
        let file = world.backup(root).await;
        let other = world.restore(file, root.join("Other"), true).await;
        assert!(!told(&other).await);
        let words = json!({ "project": other.project, "instructions": "Never push to main." });
        say(&other, "projects.update", words).await;
        assert!(told(&other).await);
        (world.owner, copy.project)
    });
    let_go(root);
    runtime().block_on(async {
        let copy = opened_with(root, owner, copy, agents()).await;
        assert!(!told(&copy).await);
        let agreed = json!({ "project": copy.project, "trusted": true, "instructions": "Never push to main." });
        say(&copy, "projects.trust", agreed).await;
        assert!(told(&copy).await);
    });
    let_go(root);
    runtime().block_on(async {
        assert!(told(&opened_with(root, owner, copy, agents()).await).await);
    });
}
