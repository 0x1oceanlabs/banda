//! Reaching Banda through `banda mcp` and account email visibility.

use super::*;

#[test]
fn an_agent_reaches_banda_through_banda_mcp() {
    let places = Places::new();
    let (mut engine, stdin, _) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let work = text(&work["id"]);
    let sent = places.ok(
        "agents.send",
        Some(work),
        json!({ "harness": "fake", "text": "hello" }),
    );
    let thread = text(&sent["task"]);

    // The session the agents module opened for the Thread got it.
    let servers = wait_for(Duration::from_secs(30), || {
        // One half written is read again.
        let bytes = std::fs::read(&places.mcp).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    })
    .expect("the session got its MCP servers");
    let server = &servers[0];
    let variables = server["env"].as_array().unwrap();
    let names: Vec<_> = variables.iter().map(|v| text(&v["name"])).collect();
    assert_eq!(names, ["BANDA_ENGINE", "BANDA_TOKEN"]);
    assert_eq!(text(&variables[1]["value"]).len(), 64);

    let mut mcp = Mcp::start(server);
    let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } });
    let welcome = mcp.ask(1, "initialize", hello)["result"].clone();
    assert_eq!(welcome["protocolVersion"], "2025-06-18");
    assert_eq!(welcome["serverInfo"]["name"], "banda");
    assert_eq!(text(&welcome["instructions"]), banda_skill::pointer());
    // A notification gets no answer: the next line answers the ping.
    mcp.tell(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    assert_eq!(mcp.ask(2, "ping", json!({}))["result"], json!({}));

    let tools = mcp.ask(3, "tools/list", json!({}))["result"]["tools"].clone();
    let names: Vec<_> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|t| text(&t["name"]))
        .collect();
    // In the list of Apps' order: the Apps', then the platform's.
    let arranging = ["panes", "open_pane", "move_pane", "close_pane"];
    assert_eq!(
        names,
        [
            &[
                "tasks",
                "read",
                "search",
                "send",
                "tell",
                "show_visual",
                "preview_visual",
                "draft_issue",
                "notify",
                "plan",
                "later",
                "wake",
                "wait",
                "ask_switch",
                "ask",
                "browser_tabs",
                "browser_snapshot",
                "browser_screenshot",
                "browser_open",
                "browser_navigate",
                "browser_act",
                "browser_wait_for",
                "browser_handoff",
                "browser_close",
                "link_pull_request",
                "unlink_pull_request",
                "list_task_pull_requests",
                "limits",
                "act",
                "problems",
                "problem",
                "find_issues",
                "screen_shot",
                "screen_windows"
            ][..],
            &arranging,
            &["skill"]
        ]
        .concat()
    );
    assert_eq!(tools[1]["inputSchema"]["required"], json!(["task"]));
    // An Agent pays for every tool's definition in each session, read or
    // not (ADR 0173, decision 5): what it lists has a budget, the whole
    // and each tool's. The numbers only fall: a tool that needs more
    // words says them in its answer, or is a command of `banda`.
    let sizes: Vec<(&str, usize)> = (tools.as_array().unwrap().iter())
        .map(|tool| {
            let said = [&tool["name"], &tool["description"], &tool["inputSchema"]];
            let size = said.iter().map(|part| part.to_string().len()).sum();
            (text(&tool["name"]), size)
        })
        .collect();
    let whole: usize = sizes.iter().map(|(_, size)| size).sum();
    assert!(
        // list: engine-tools-whole-bytes
        whole <= 34_800,
        "the tools' definitions are {whole} bytes, over their budget"
    );
    // A tool of Banda's own says what it takes in its description: its
    // params' type says no second one at the schema's root, which an Agent
    // would pay for (`Tool::new`).
    let twice: Vec<_> = (tools.as_array().unwrap().iter())
        .filter(|tool| !tool["inputSchema"]["description"].is_null())
        .map(|tool| text(&tool["name"]))
        .collect();
    assert_eq!(twice, [] as [&str; 0]);
    // list: engine-tool-bytes
    let long: Vec<_> = sizes.iter().filter(|(_, size)| *size > 3_100).collect();
    assert!(long.is_empty(), "over a tool's budget: {long:?}");
    // A tool's hints come from its method's line (ADR 0173, decision 2):
    // one that reads says so, and one that acts says nothing,
    // unless it does no harm.
    let marked = |mark: fn(&Value) -> bool| -> Vec<&str> {
        let tools = tools.as_array().unwrap().iter();
        tools
            .filter(|tool| mark(tool))
            .map(|tool| text(&tool["name"]))
            .collect()
    };
    let reads = marked(|tool| tool["annotations"] == json!({ "readOnlyHint": true }));
    assert_eq!(
        reads,
        [
            "tasks",
            "read",
            "search",
            "preview_visual",
            "browser_tabs",
            "browser_snapshot",
            "browser_screenshot",
            "browser_wait_for",
            "list_task_pull_requests",
            "limits",
            "problems",
            "problem",
            "find_issues",
            "screen_windows",
            "panes",
            "skill"
        ]
    );
    // A new one here is a claim to check: Codex's reviewer judges its
    // calls no more (ADR 0219).
    let harmless = marked(|tool| {
        tool["annotations"] == json!({ "destructiveHint": false, "openWorldHint": false })
    });
    assert_eq!(harmless, ["plan", "ask"]);
    assert_eq!(
        marked(|tool| !tool["annotations"].is_null()).len(),
        reads.len() + harmless.len(),
        "no other hint"
    );
    // The tools the brief names are kept loaded, for a client that puts
    // off the rest; `problems` among them, by the topic of its name.
    let kept = marked(|tool| tool["_meta"]["anthropic/alwaysLoad"] == true);
    let named = [
        "show_visual",
        "preview_visual",
        "plan",
        "later",
        "wake",
        "wait",
        "ask",
        "problems",
        "skill",
    ];
    assert_eq!(kept, named);
    // A tool's words are for its Agent, who reads no ADR and calls no
    // method by its own name (ADR 0173, decision 6): the tool's name says
    // it.
    // Those it does seldom too, whose words are their commands' help.
    let every = places.ok("projects.tools", None, json!({}));
    let methods: Vec<&str> = (every.as_array().unwrap().iter())
        .map(|tool| text(&tool["method"]))
        .collect();
    let mut inward = Vec::new();
    for tool in every.as_array().unwrap() {
        let words = tool.to_string();
        if words.contains("ADR ") {
            inward.push(format!("{}: an ADR", text(&tool["name"])));
        }
        for method in methods
            .iter()
            .filter(|method| words.contains(&format!("`{method}`")))
        {
            inward.push(format!("{}: {method}", text(&tool["name"])));
        }
    }
    assert_eq!(inward, Vec::<String>::new());

    // An Agent reads what broke in Banda, to look into it (ADR 0039).
    let (error, listed) = mcp.call(90, "problems", json!({}));
    assert!(!error, "{listed}");
    assert!(serde_json::from_str::<Value>(&listed).unwrap()["problems"].is_array());
    let (error, said) = mcp.call(91, "problem", json!({ "fingerprint": "0000" }));
    assert!(error, "{said}");
    // And how much of the limits is left, before a long task (ADR 0043).
    let (error, limits) = mcp.call(92, "limits", json!({}));
    assert!(!error, "{limits}");
    assert!(serde_json::from_str::<Value>(&limits).unwrap()["limits"].is_array());

    let (error, threads) = mcp.call(4, "tasks", json!({}));
    assert!(!error, "{threads}");
    let threads: Value = serde_json::from_str(&threads).unwrap();
    assert_eq!(threads["tasks"][0]["id"], thread);
    let (error, read) = mcp.call(5, "read", json!({ "task": thread }));
    assert!(!error, "{read}");
    assert_eq!(
        serde_json::from_str::<Value>(&read).unwrap()["task"]["id"],
        thread
    );

    let nowhere = uuid::Uuid::now_v7().to_string();
    let (error, said) = mcp.call(6, "read", json!({ "task": nowhere }));
    assert!(error);
    assert!(
        said.contains("There is no such Task. Nothing was done."),
        "{said}"
    );
    let (error, said) = mcp.call(7, "read", json!({ "task": "nope" }));
    assert!(error && said.contains("do not fit"), "{said}");
    // A tool's mistyped field is refused by its name, not passed over
    // (ADR 0171, decision 4).
    let (error, said) = mcp.call(70, "tasks", json!({ "scpe": "person" }));
    assert!(error && said.contains("takes no `scpe`"), "{said}");
    let (error, said) = mcp.call(8, "send", json!({ "task": thread, "text": "hi" }));
    assert!(error && said.contains("your own Task"), "{said}");
    let new_thread = json!({ "harness": "fake", "text": "hi" });
    let (error, said) = mcp.call(11, "send", new_thread.clone());
    assert!(!error, "{said}");
    let started = serde_json::from_str::<Value>(&said).unwrap()["task"].clone();
    assert_ne!(started, thread);
    // A request sent again is one command: it gets the first answer and
    // starts no other Thread (ADR 0082, decision 4).
    let (error, again) = mcp.call(11, "send", new_thread.clone());
    assert!(!error && again == said, "{again}");
    // Its receipt keeps a hash of the arguments: the same request ID that
    // asks otherwise, which MCP forbids, is refused and starts nothing.
    let otherwise = json!({ "harness": "fake", "text": "bye" });
    let (error, other) = mcp.call(11, "send", otherwise);
    assert!(error && other.contains("Refused (conflict)"), "{other}");
    // The name the tool had still answers, though no list shows it (ADR
    // 0138, decision 5).
    let (error, threads) = mcp.call(20, "threads", json!({}));
    assert!(!error, "{threads}");
    let threads: Value = serde_json::from_str(&threads).unwrap();
    assert_eq!(threads["tasks"].as_array().unwrap().len(), 2, "{threads}");

    // It puts its Thread on the screen, in its Project, without the focus.
    let shown = json!({ "kind": "agents.task", "args": { "thread": thread } });
    let (error, said) = mcp.call(12, "open_pane", shown);
    assert!(!error, "{said}");
    let (error, said) = mcp.call(13, "panes", json!({}));
    assert!(!error, "{said}");
    let seen: Value = serde_json::from_str(&said).unwrap();
    let pane = &seen[0]["columns"][0]["panes"][0];
    assert_eq!(
        (pane["project"].clone(), pane["yours"].clone()),
        (json!(work), json!(true))
    );
    // As a Group of its own, as the agents' window part says a Thread
    // opens (ADR 0065, decision 7).
    let arranged = places.ok("workspaces.list", None, json!({}));
    let column = &arranged["workspaces"][0]["columns"][0];
    assert_eq!(column["panes"][0]["id"], pane["id"]);
    assert!(column["group"].is_string(), "{column}");
    // What it opens with no place goes into that Group, as a Deck right of
    // the Thread: its session's pass names the Thread (ADR 0065, decision
    // 7; ADR 0083, decision 2).
    // A Diff with no scope would break for the Person: it is refused, and
    // told one (#486).
    let (error, said) = mcp.call(24, "open_pane", json!({ "kind": "git.diff", "args": {} }));
    assert!(error && said.contains("scope"), "{said}");
    let changes = json!({ "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    let (error, said) = mcp.call(19, "open_pane", changes);
    assert!(!error, "{said}");
    let diff = serde_json::from_str::<Value>(&said).unwrap()["pane"].clone();
    let arranged = places.ok("workspaces.list", None, json!({}));
    let deck = &arranged["workspaces"][0]["columns"][1];
    assert_eq!(deck["panes"][0]["id"], diff, "{arranged}");
    assert_eq!(deck["group"], column["group"], "{deck}");
    assert_eq!(deck["display"], "deck", "{deck}");
    // A file opens by its path and a line alone: how it shows, and
    // editing it, are the Person's. Its path is held in no Project
    // (#1910).
    let file = |args: Value| json!({ "kind": "files.file", "args": args });
    let editing = file(json!({ "path": "README.md", "edit": true }));
    let (error, said) = mcp.call(21, "open_pane", editing);
    assert!(
        error && said.starts_with("Refused (forbidden): `edit` is your Person's to give"),
        "{said}"
    );
    let (error, said) = mcp.call(22, "open_pane", file(json!({ "line": 3 })));
    assert!(error && said.starts_with("Refused (invalid)"), "{said}");
    let outside = file(json!({ "path": "/etc/hostname", "line": 1 }));
    let (error, said) = mcp.call(23, "open_pane", outside);
    assert!(!error, "{said}");
    let (error, said) = mcp.call(
        14,
        "open_pane",
        json!({ "kind": "terminal.terminal", "args": {} }),
    );
    // A terminal with no line would be a shell opened as the Person: an
    // Agent's has one line typed, which the Person runs (ADR 0151).
    assert!(
        error && said.contains("your Person runs with Enter"),
        "{said}"
    );
    // The words a Thread's Pane sends first are the Person's to give
    // (ADR 0083, decision 3): its tool says so, and what to call instead.
    let asking = json!({ "thread": null, "ask": "hi" });
    let (error, said) = mcp.call(
        18,
        "open_pane",
        json!({ "kind": "agents.task", "args": asking }),
    );
    assert!(
        error && said.starts_with("Refused (forbidden): `ask` is your Person's to give"),
        "{said}"
    );
    assert!(said.contains("call `send`"), "{said}");

    // What an Agent does seldom is a command of `banda`, and no tool (ADR
    // 0173, decision 4): a call by the tool's name says which command
    // does it now, and does nothing.
    let keys = || std::fs::read_to_string(places.config.join("keys.toml")).unwrap_or_default();
    let maximize = json!({ "key": "Alt+M", "action": "column.maximize" });
    let (error, said) = mcp.call(15, "keys_bind", maximize);
    assert!(error, "{said}");
    assert!(
        said.starts_with(
            "keys_bind is a command of `banda` now, and no tool: run `banda keys_bind --help`"
        ),
        "{said}"
    );
    // Where that shell only reads, it is not sent back to a tool.
    assert!(
        said.ends_with(
            " Nothing was done. If `banda` is read-only in your shell and you need to make a \
             change, ask the Person to make it."
        ),
        "{said}"
    );
    assert!(!keys().contains("column.maximize"), "{}", keys());
    // Codex keeps them as tools: its sandbox lets its shell reach no
    // engine, and it loads a tool's words only as it looks for one.
    let mut codex = Mcp::start(server);
    let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "codex-mcp-client", "version": "1" } });
    codex.ask(1, "initialize", hello);
    let whole = codex.ask(2, "tools/list", json!({}))["result"]["tools"].clone();
    let whole: Vec<_> = (whole.as_array().unwrap().iter())
        .map(|t| text(&t["name"]).to_owned())
        .collect();
    assert_eq!(whole.len(), names.len() + 27, "{whole:?}");
    assert!(whole.iter().any(|name| name == "keys_bind"), "{whole:?}");
    let (error, said) = codex.call(3, "keys_list", json!({ "find": "panel whole card" }));
    assert!(!error && said.contains("column.maximize"), "{said}");
    // Under its session's pass, in its shell, it binds a key that stays in
    // the window; only its Person binds one that acts as them, by its
    // action's id written in any way the look reads it (ADR 0083,
    // decision 3).
    let pass: serde_json::Map<String, Value> = (variables.iter())
        .map(|v| (text(&v["name"]).to_owned(), v["value"].clone()))
        .collect();
    let pass = Value::Object(pass);
    // The Project's log too: page by page it is what `banda follow` prints
    // under the same pass, none left out and none told twice (#5315).
    let mut page = |asked: Value| {
        let (error, said) = codex.call(4, "follow", asked);
        assert!(!error, "{said}");
        let page: Value = serde_json::from_str(&said).unwrap();
        let events = page["events"].as_array().unwrap().clone();
        (events, page["at"].as_i64().unwrap(), page["more"] == true)
    };
    let (mut paged, mut at, mut more) = (Vec::new(), 0, true);
    while more {
        let (events, stands, goes_on) = page(json!({ "after": at, "limit": 3 }));
        assert!(events.len() == 3 || !goes_on, "{events:?}");
        paged.extend(events);
        (at, more) = (stands, goes_on);
    }
    let followed = |filter: &[&str]| -> Vec<Value> {
        let follow = ["follow", "--project", work, "--until-idle"];
        let followed = places.as_agent(&pass, &[&follow[..], filter].concat());
        assert!(followed.status.success(), "{followed:?}");
        let said = String::from_utf8(followed.stdout).unwrap();
        let events = said.lines().map(|line| serde_json::from_str(line).unwrap());
        events
            .filter(|event: &Value| event["seq"].as_i64().unwrap() <= at)
            .collect()
    };
    assert!(paged.len() > 3, "{paged:?}");
    assert_eq!(paged, followed(&[]));
    // By App and by kind, as the command's flags say it.
    let asked = json!({ "after": 0, "app": "agents", "kinds": ["thread.started"] });
    let (mut started_there, _, _) = page(asked);
    started_there.retain(|event| event["seq"].as_i64().unwrap() <= at);
    assert!(!started_there.is_empty());
    let same = followed(&["--module", "agents", "--kind", "thread.started"]);
    assert_eq!(started_there, same);
    // A filter given empty is none: nothing is passed over unsaid.
    let blank = json!({ "after": 0, "limit": 2, "app": "", "subject": "", "kinds": [] });
    assert_eq!(page(blank).0, paged[..2]);
    // With no place it reads nothing, and says where the log stands.
    let (nothing, now, more) = page(json!({}));
    assert!(nothing.is_empty() && !more && now >= at, "{now}, {at}");
    for (asked, why) in [
        (
            json!({ "after": 999_999_999 }),
            "with no `after` says where it stands",
        ),
        (json!({ "after": 0, "limit": 0 }), "`limit` is 1 to 200"),
        (json!({ "module": "agents" }), "unknown field `module`"),
    ] {
        let (error, said) = codex.call(5, "follow", asked);
        assert!(error && said.contains(why), "{said}");
    }
    drop(codex);
    // To a client whose shell reaches the engine it is the command.
    let (error, said) = mcp.call(16, "follow", json!({}));
    assert!(
        error && said.contains("run `banda follow --help`"),
        "{said}"
    );
    let bound = places.as_agent(
        &pass,
        &["keys_bind", "--key", "Alt+M", "--action", "column.maximize"],
    );
    assert!(bound.status.success(), "{bound:?}");
    assert!(keys().contains("column.maximize"), "{}", keys());
    let ask = json!({ "key": "Ctrl+Alt+H", "action": "task.new", "args": { "ask": "hello" } });
    for action in ["task.new", " task.new"] {
        let asked = ["keys_bind", "--key", "Ctrl+Alt+H", "--action", action];
        let refused = places.as_agent(
            &pass,
            &[&asked[..], &["--args", r#"{"ask":"hello"}"#]].concat(),
        );
        let said = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(5), "{refused:?}");
        assert!(said.contains("Only your Person binds"), "{said}");
    }
    assert!(!keys().contains("task.new"), "{}", keys());
    places.ok("keys.bind", None, ask);
    assert!(keys().contains(r#"action = "task.new""#), "{}", keys());

    let (error, said) = mcp.call(9, "skill", json!({ "topic": "sidebar" }));
    assert!(!error);
    assert!(said.contains("sidebar.toml"), "{said}");
    let unknown = mcp.ask(10, "resources/list", json!({}));
    assert_eq!(unknown["error"]["code"], -32601);
    // Another session numbers its requests from one again: its request 11
    // is a command of its own.
    let mut next = Mcp::start(server);
    let (error, said) = next.call(11, "send", new_thread);
    assert!(!error, "{said}");
    let other = serde_json::from_str::<Value>(&said).unwrap()["task"].clone();
    assert_ne!(other, started);
    next.end();
    mcp.end();

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}

/// The email of an account is the signed-in one's own or not said, to its
/// Person and to an Agent alike (#1202): Claude Code keeps the address
/// apart from its sign-in, and reports it all the same.
#[test]
fn an_accounts_email_is_its_own_or_not_said_to_a_person_and_an_agent() {
    /// What the fake agent reports, as Claude Code its `.claude.json`'s.
    const SAID: &str = "person@example.invalid";
    const NOW: &str = "now@example.invalid";
    let places = Places::new();
    let folder = places.config.join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let list = std::fs::read_to_string(places.config.join("harnesses.toml")).unwrap();
    let list = format!(
        "{list}\n[[harness]]\nid = \"work\"\nof = \"claude\"\ncommand = {:?}\nenv = {{ CLAUDE_CONFIG_DIR = {:?}, FAKE_AGENT_HOME = {:?} }}\n",
        common::fake_agent().display().to_string(),
        folder.display().to_string(),
        folder.display().to_string(),
    );
    std::fs::write(folder.join("signed-in"), "yes").unwrap();
    std::fs::write(places.config.join("harnesses.toml"), list).unwrap();
    let signed_in = |token: Option<&str>, profile: &str, email: &str| {
        let login = json!({ "claudeAiOauth": { "accessToken": "at", "accountUuid": token } });
        std::fs::write(folder.join(".credentials.json"), login.to_string()).unwrap();
        let kept = json!({ "oauthAccount": { "accountUuid": profile, "emailAddress": email } });
        std::fs::write(folder.join(".claude.json"), kept.to_string()).unwrap();
    };
    let (mut engine, stdin, _) = places.serve();
    let work = places.ok("projects.create", None, json!({ "name": "Work" }));
    let hello = json!({ "harness": "fake", "text": "hello" });
    places.ok("agents.send", Some(text(&work["id"])), hello);
    let shells = wait_for(Duration::from_secs(30), || {
        serde_json::from_slice::<Value>(&std::fs::read(&places.shells).ok()?).ok()
    })
    .expect("the session told what its shells get");

    let status = ["account", "status", "work"];
    for (token, profile, kept, own, another) in [
        (Some("acc-1"), "acc-1", SAID, Some(SAID), None),
        (Some("acc-1"), "acc-2", SAID, None, Some(true)),
        // Signed in again elsewhere since the Harness said it.
        (Some("acc-3"), "acc-3", NOW, Some(NOW), None),
        // The one kept since is another's, not the one that was said.
        (Some("acc-1"), "acc-2", NOW, Some(SAID), None),
        // No ID to tell by: the address stays as it was said.
        (None, "acc-2", SAID, Some(SAID), None),
        (None, "acc-2", NOW, Some(SAID), None),
    ] {
        signed_in(token, profile, kept);
        let account = places.ok("harnesses.account", None, json!({ "harness": "work" }));
        let mut told = vec![account["account"]["signed_in_as"].clone()];
        for said in [
            places.banda(&status).output().unwrap(),
            places.as_agent(&shells["session"], &status),
        ] {
            assert!(said.status.success(), "{said:?}");
            let said: Value = serde_json::from_slice(&said.stdout).unwrap();
            told.push(said["signed_in_as"].clone());
        }
        for who in told {
            assert_eq!(who["signed_in"], true, "{who}");
            assert_eq!(who["email"].as_str(), own, "{token:?} {who}");
            assert_eq!(who["email_of_another"].as_bool(), another, "{who}");
        }
    }

    drop(stdin);
    assert!(engine.wait().unwrap().success());
}
