use super::*;

/// What the engine tells the fake it can show as it starts it, read from
/// the first frame of its recording.
async fn shown() -> Value {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut harness = harnesses().find("fake").unwrap().clone();
    harness.record = Some(kept.path().join("recordings"));
    let world = World::new_with(root.path(), Agents::new(Harnesses::new(vec![harness]))).await;
    ask_session(&world, None).await;

    let mut files = std::fs::read_dir(kept.path().join("recordings")).unwrap();
    let file = files.next().unwrap().unwrap().path();
    assert!(files.next().is_none(), "one file for the one start");
    let recording = std::fs::read_to_string(file).unwrap();
    let first: Value = serde_json::from_str(recording.lines().next().unwrap()).unwrap();
    assert_eq!(
        (&first["to"], &first["frame"]["method"]),
        (&json!("agent"), &json!("initialize"))
    );
    first["frame"]["params"]["clientCapabilities"].clone()
}

/// The engine always tells a Harness it shows sub-agents (ADR 0103,
/// decision 7).
#[tokio::test]
async fn banda_declares_sub_agents() {
    let shows = shown().await;
    assert_eq!(shows["subagents"], json!({}), "{shows}");
    assert_eq!(shows["elicitation"], json!({ "form": {} }), "{shows}");
}

/// `threads`, `read` and `send` are tools from the methods table (ADR
/// 0019): their MCP names, their methods, their `///` and the schema of
/// their params, with only what an Agent sets.
#[tokio::test]
async fn threads_one_thread_send_show_visual_and_preview_visual_are_an_agents_tools() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = World::open(root.path(), owner).await;
    let agent = Participant::Agent(AgentId::new());
    let mut tools = kernel
        .call(agent, "projects.tools", None, None, Value::Null)
        .await
        .unwrap();
    // The machine's module `harnesses` comes first, with its own.
    let machine = tools.as_array_mut().unwrap();
    assert!(
        machine
            .iter()
            .any(|tool| tool["method"] == "harnesses.limits")
    );
    machine.retain(|tool| !tool["method"].as_str().unwrap().starts_with("harnesses."));
    // The last: its own Question taken back (#3492).
    let back = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&back["name"], &back["method"], &back["seldom"]),
        (&json!("unask"), &json!("agents.unask"), &json!(true))
    );
    // Before it: what its Person decided, read across Tasks (#3445).
    let decided = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&decided["name"], &decided["method"], &decided["kind"]),
        (
            &json!("decisions"),
            &json!("agents.decisions"),
            &json!("call")
        )
    );
    // Before it: another Task's Question pointed at in its turn (#3493).
    let point = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&point["name"], &point["method"], &point["seldom"]),
        (&json!("point"), &json!("agents.point"), &json!(true))
    );
    // Before it: its Person asked to decide, with what it is about (ADR
    // 0191).
    let decide = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&decide["name"], &decide["method"]),
        (&json!("ask"), &json!("agents.ask"))
    );
    assert_eq!(
        decide["schema"]["required"],
        json!(["title", "about", "choices"])
    );
    // Before it: its Person asked to move Tasks to another account (#2866).
    let ask = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&ask["name"], &ask["method"]),
        (&json!("ask_switch"), &json!("agents.ask_switch"))
    );
    assert_eq!(ask["schema"]["required"], json!(["tasks", "harness"]));
    // Before it: the Task it waits for (ADR 0166, decision 5), or the
    // time (#3300).
    let wait = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&wait["name"], &wait["method"]),
        (&json!("wait"), &json!("agents.wait"))
    );
    assert_eq!(wait["schema"]["required"], Value::Null);
    for field in ["task", "at", "after", "every", "off"] {
        assert!(wait["schema"]["properties"][field].is_object(), "{field}");
    }
    // Before it: its own Thread put off while it waits, and woken (ADR
    // 0074), with only what an Agent sets.
    let wake = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&wake["name"], &wake["method"]),
        (&json!("wake"), &json!("agents.wake"))
    );
    assert_eq!(
        wake["schema"]["required"],
        Value::Null,
        "its own by default"
    );
    let later = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&later["name"], &later["method"]),
        (&json!("later"), &json!("agents.later"))
    );
    let fields = later["schema"]["properties"].as_object().unwrap();
    let mut names: Vec<_> = fields.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(names, ["after", "task", "until"]);
    // Then its Task's Plan, which it keeps for its Person (ADR 0163).
    let plan = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&plan["name"], &plan["method"]),
        (&json!("plan"), &json!("agents.plan"))
    );
    assert_eq!(plan["schema"]["required"], Value::Null, "none reads it");
    // Then a line the Agent tells its Person when its turn ends.
    let notify = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&notify["name"], &notify["method"]),
        (&json!("notify"), &json!("agents.notify"))
    );
    assert_eq!(notify["schema"]["required"], json!(["text"]));
    // An issue the Agent drafts, which only its Person sends.
    let draft = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&draft["name"], &draft["method"]),
        (&json!("draft_issue"), &json!("agents.draft_issue"))
    );
    assert_eq!(
        draft["schema"]["required"],
        json!(["title", "body"]),
        "its fingerprint is left out for an issue about no Problem"
    );
    let preview = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&preview["name"], &preview["method"]),
        (&json!("preview_visual"), &json!("agents.preview_visual"))
    );
    assert!(
        preview["description"]
            .as_str()
            .unwrap()
            .contains("before show_visual")
    );
    let show = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&show["name"], &show["method"]),
        (&json!("show_visual"), &json!("agents.show_visual"))
    );
    let description = show["description"].as_str().unwrap();
    assert!(description.starts_with("Shows your Person a finished HTML page"));
    assert!(
        description.contains("--chart-1 to --chart-6"),
        "{description}"
    );
    let given: Vec<_> = show["schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(given, ["html", "title", "height"]);
    assert_eq!(
        show["schema"]["required"],
        json!(["html", "title"]),
        "with no height, the page is laid out for it"
    );
    // `tell`: a Task, its Project when it is another, and words.
    let tell = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&tell["name"], &tell["method"]),
        (&json!("tell"), &json!("agents.tell"))
    );
    assert_eq!(tell["schema"]["required"], json!(["task", "text"]));
    let send = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&send["name"], &send["method"]),
        (&json!("send"), &json!("agents.send"))
    );
    // A command: `banda mcp` sends it again after a broken connection,
    // as its receipt keeps it from running twice (ADR 0082, decision 4).
    assert_eq!(send["kind"], "command");
    let description = send["description"].as_str().unwrap();
    assert!(
        description.starts_with("Writes into a Task of this Project"),
        "{description}"
    );
    let given: Vec<_> = send["schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    // And `copy`: an Agent may start a Task in a Copy too (ADR 0145);
    // `project`, for a Task of another Project (ADR 0166).
    assert_eq!(given, ["task", "project", "harness", "text", "copy"]);
    // `search`: the window's own call, an Agent's tool too (#4898).
    let search = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&search["name"], &search["method"], &search["does"]),
        (&json!("search"), &json!("agents.search"), &json!("read"))
    );
    assert_eq!(search["schema"]["required"], json!(["words"]));
    let thread = json!({
        "type": "string",
        "format": "uuid",
        "description": "The Task's ID, as `tasks` lists it."
    });
    let read = tools[1].clone();
    assert_eq!(
        tools,
        json!([
            {
                "name": "tasks",
                "method": "agents.tasks",
                "kind": "call",
                "does": "read",
                "description": "The Tasks of this Project, the latest first, and how each \
                    stands. With `scope: person`, your Person's other Projects' too, on any \
                    machine, as short cards. In a Project your Person has not trusted you get \
                    no cards: ask them for a Task's ID.",
                "schema": {
                    "type": "object",
                    "properties": {
                        "scope": { "$ref": "#/$defs/Scope", "default": "project" },
                        "limit": {
                            "type": ["integer", "null"],
                            "format": "uint16",
                            "minimum": 0,
                            "maximum": 65535,
                            "description": "Each list's latest so many, and the pinned.",
                            "default": null
                        },
                        "short": {
                            "type": "boolean",
                            "description": "As short cards.",
                            "default": false
                        },
                        "waits": {
                            "type": "boolean",
                            "description": "Only those waiting for your Person.",
                            "default": false
                        },
                        "task": {
                            "type": ["string", "null"],
                            "format": "uuid",
                            "description": "That Task; with `short`, its card.",
                            "default": null
                        },
                        "started": {
                            "type": "boolean",
                            "description": "Only those you started, as cards.",
                            "default": false
                        }
                    },
                    "$defs": { "Scope": {
                        "oneOf": [
                            { "type": "string", "const": "project", "description": "This Project's." },
                            {
                                "type": "string",
                                "const": "person",
                                "description": "Your Person's other Projects' too, in `elsewhere`."
                            }
                        ],
                        "description": "Whose Tasks."
                    } }
                },
                "was": ["threads"]
            },
            {
                "name": "read",
                "method": "agents.entries",
                "kind": "call",
                "does": "read",
                "description": "One Task, in few words: its latest messages and replies whole, \
                    each call by its title and how it stands, and how its turns stand. \
                    `earlier` in the answer says more came before: pass it as `before`.",
                "schema": read["schema"].clone()
            }
        ])
    );
    let fields = read["schema"]["properties"].as_object().unwrap();
    let mut names: Vec<_> = fields.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(names, ["before", "entry", "project", "task"]);
    assert_eq!(read["schema"]["properties"]["task"], thread);
    assert_eq!(read["schema"]["required"], json!(["task"]));
}

/// An Agent reads a Task in few words (#331): a message with its text, a
/// call by its title and how much it holds, no thought; and one entry
/// whole when it asks for it.
#[tokio::test]
async fn an_agent_reads_a_task_in_few_words_and_one_entry_whole() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "run the tests").await;
    let read = (world.call(world.agent(), "agents.entries", json!({ "task": task })))
        .await
        .unwrap();
    assert_eq!(read["task"]["id"], task);
    assert_eq!(read["at"], json!(view.at));
    let turns = json!([{ "id": view.turns[0].id, "state": "done" }]);
    assert_eq!(read["turns"], turns);
    assert_eq!(
        (&read["earlier"], &read["whole"]),
        (&Value::Null, &Value::Null)
    );
    let entries = read["entries"].as_array().unwrap();
    let shown: Vec<&Item> = (view.items.iter())
        .filter(|item| !matches!(item.body, Body::Thought { .. }))
        .collect();
    let ids: Vec<Value> = shown.iter().map(|item| json!(item.id)).collect();
    let read_ids: Vec<Value> = entries.iter().map(|entry| entry["id"].clone()).collect();
    assert_eq!(read_ids, ids, "every entry but a thought, in its order");
    assert_eq!(
        entries[0],
        json!({
            "id": shown[0].id,
            "turn": view.turns[0].id,
            "by": "person",
            "at": shown[0].at,
            "body": { "kind": "message", "text": "run the tests" }
        })
    );
    let call = (entries.iter())
        .find(|entry| entry["body"]["kind"] == "tool")
        .expect("its call");
    let printed = "test one ... ok\ntest two ... ok\n";
    assert_eq!(call["by"], "agent");
    assert_eq!(
        (&call["body"]["status"], &call["body"]["holds"]),
        (&json!("done"), &json!(printed.chars().count()))
    );
    let mut fields: Vec<&str> = (call["body"].as_object().unwrap().keys())
        .map(String::as_str)
        .collect();
    fields.sort();
    assert_eq!(fields, ["holds", "kind", "status", "title", "tool"]);

    // One entry whole: what its command printed.
    let ask = json!({ "task": task, "entry": call["id"] });
    let whole = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap();
    assert_eq!(whole["whole"]["body"]["output"]["text"], printed);
    assert_eq!((&whole["entries"], &whole["turns"]), (&json!([]), &turns));

    // A message whole names the turn it asked for, as on the page.
    let ask = json!({ "task": task, "entry": shown[0].id });
    let whole = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap();
    assert_eq!(whole["whole"]["body"]["text"], "run the tests");
    assert_eq!(whole["turns"], turns);

    // One entry or a page, not both.
    let ask = json!({ "task": task, "entry": call["id"], "before": call["id"] });
    let refused = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    let ask = json!({ "task": task, "entry": ItemId::new() });
    let refused = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap_err();
    assert_eq!(
        (refused.code, refused.message.as_str()),
        (Code::NotFound, "This Task has no such entry.")
    );
}

/// A long Task is read a page at a time, the latest first, and a long
/// message keeps its start and its end (#331).
#[tokio::test]
async fn a_long_task_is_read_in_pages_and_a_long_message_keeps_its_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let long = format!("start {} end", "x".repeat(9_000));
    let (task, _) = world.finish(None, &long).await;
    for _ in 0..3 {
        world.finish(Some(&task), &long).await;
    }
    let (_, view) = world.finish(Some(&task), "the last").await;
    let shown: Vec<Value> = (view.items.iter())
        .filter(|item| !matches!(item.body, Body::Thought { .. }))
        .map(|item| json!(item.id))
        .collect();
    assert!(shown.len() < view.items.len(), "the Agent thought");

    let mut pages: Vec<Vec<Value>> = Vec::new();
    let mut ask = json!({ "task": task });
    loop {
        let read = (world.call(world.agent(), "agents.entries", ask.clone()))
            .await
            .unwrap();
        let entries = read["entries"].as_array().unwrap();
        let size: usize = (entries.iter())
            .map(|entry| entry["body"]["text"].as_str().map_or(0, str::len))
            .sum();
        assert!(size <= 25_000, "a page stays small: {size}");
        pages.push(entries.iter().map(|entry| entry["id"].clone()).collect());
        if pages.len() == 1 {
            let last = entries.last().unwrap();
            assert_eq!(last["body"]["text"], "You said: the last");
            let cut = &entries[entries.len() - 3]["body"];
            let text = cut["text"].as_str().unwrap();
            assert!(text.starts_with("You said: start xxx"), "{text}");
            assert!(text.ends_with("xxx end"), "{text}");
            let left_out = cut["left_out"].as_u64().unwrap();
            assert!(text.contains(&format!("\n[… {left_out} characters left out …]\n")));
            assert_eq!(left_out, long.chars().count() as u64 + 10 - 4_000);
        }
        match &read["earlier"] {
            Value::Null => break,
            earlier => {
                assert_eq!(earlier, &pages.last().unwrap()[0]);
                ask = json!({ "task": task, "before": earlier });
            }
        }
    }
    assert!(pages.len() > 1, "it takes more than a page");
    pages.reverse();
    assert_eq!(pages.concat(), shown, "each entry once, in its order");
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "a page names its local images by Unix paths: Windows' come with ADR 0090's paths in the page (decision 7)"
)]
async fn an_agent_shows_its_person_a_visual_in_its_own_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let listed = world.threads().await.threads;
    let agent = Participant::Agent(listed[0].agent);
    let page = "<!doctype html><p style=\"color:var(--primary)\">Hi</p>";
    let show = |who, title: &str, height: u32| {
        world.call(
            who,
            "agents.show_visual",
            json!({ "html": page, "title": title, "height": height }),
        )
    };

    // The Agent's own Thread shows it, after what the turn said, by the Agent.
    let said = show(agent, " A mockup ", 12).await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Shown to your Person above your reply.")
    );
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view)[1..],
        ["message: Waiting.", "visual: A mockup (80px)"]
    );
    let item = view.items.last().unwrap();
    assert_eq!(item.author, agent);
    assert_eq!(json!(item.turn), sent["turn"]);
    let Body::Visual { visual, .. } = &item.body else {
        panic!("a Visual")
    };
    let read = world
        .call(world.person(), "agents.visual", json!({ "visual": visual }))
        .await
        .unwrap();
    assert_eq!(read["html"], page);
    // A window is given a token for its page, an hour's; its Agent none.
    let link = world
        .call(
            world.person(),
            "agents.visual_link",
            json!({ "visual": visual }),
        )
        .await
        .unwrap();
    assert_eq!(link["token"].as_str().unwrap().len(), 64);
    assert!(link["until"].as_i64().unwrap() > banda_kernel::now_ms());
    // As the Agent wrote it, for a window that dresses it itself; dressed
    // where the window asks so.
    assert_eq!(link["dressed"], false);
    let dressed = world
        .call(
            world.person(),
            "agents.visual_link",
            json!({ "visual": visual, "dressed": true }),
        )
        .await
        .unwrap();
    assert_eq!(dressed["dressed"], true);
    let own = world
        .call(agent, "agents.visual_link", json!({ "visual": visual }))
        .await
        .unwrap_err();
    assert_eq!(own.code, Code::Forbidden);
    let none = world
        .call(
            world.person(),
            "agents.visual_link",
            json!({ "visual": TurnId::new() }),
        )
        .await
        .unwrap_err();
    assert_eq!(none.message, "There is no such Visual.");

    // A Person has no Thread to show it in; a page is needed.
    let person = show(world.person(), "t", 300).await.unwrap_err();
    assert_eq!(person.code, Code::Forbidden);
    let empty = world
        .call(
            agent,
            "agents.show_visual",
            json!({ "html": "", "title": "t", "height": 300 }),
        )
        .await
        .unwrap_err();
    assert_eq!(
        empty.message,
        "A Visual needs its page: a whole HTML document."
    );
    // A local image goes into the page as it is kept; one not there, or
    // not an image, refuses the page, as a page sized by its frame does.
    let pictures = tempfile::tempdir().unwrap();
    let dot = pictures.path().join("dot.png");
    std::fs::write(&dot, b"\x89PNG\r\n\x1a\nrest").unwrap();
    let secret = pictures.path().join("secret.png");
    std::fs::write(&secret, b"TOKEN=hunter2").unwrap();
    let with = |src: &std::path::Path| format!("<!doctype html><img src=\"{}\">", src.display());
    let shown = world
        .call(
            agent,
            "agents.show_visual",
            json!({ "html": with(&dot), "title": "A dot", "height": 100 }),
        )
        .await
        .unwrap();
    assert!(shown.as_str().unwrap().starts_with("Shown"));
    let view = world.thread(&thread).await;
    let Body::Visual { visual, .. } = &view.items.last().unwrap().body else {
        panic!("a Visual")
    };
    let kept = world
        .call(world.person(), "agents.visual", json!({ "visual": visual }))
        .await
        .unwrap();
    assert_eq!(
        kept["html"],
        "<!doctype html><img src=\"data:image/png;base64,iVBORw0KGgpyZXN0\">"
    );
    for (html, said) in [
        (with(&secret), format!("{}: not an image", secret.display())),
        (
            with(&pictures.path().join("gone.png")),
            "gone.png: not found".into(),
        ),
        (
            "<!doctype html><div style=\"height:100vh\"></div>".into(),
            "(vh)".into(),
        ),
    ] {
        let refused = world
            .call(
                agent,
                "agents.show_visual",
                json!({ "html": html, "title": "t", "height": 300 }),
            )
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid);
        assert!(refused.message.contains(&said), "{}", refused.message);
    }
    let none = world
        .call(
            world.person(),
            "agents.visual",
            json!({ "visual": TurnId::new() }),
        )
        .await
        .unwrap_err();
    assert_eq!(none.message, "There is no such Visual.");

    // Once its turn ended, nothing shows, and no page is left behind.
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world.until(&thread, |v| !ongoing(v, &sent["turn"])).await;
    let late = show(agent, "Late", 300).await.unwrap_err();
    assert_eq!(late.message, "A Visual shows in a turn that runs.");
    let kept = std::fs::read_dir(root.path().join(".data/projects"))
        .unwrap()
        .flat_map(|project| std::fs::read_dir(project.unwrap().path().join("visuals")).unwrap())
        .count();
    assert_eq!(kept, 2, "only the Visuals that showed keep their pages");
}

#[tokio::test]
async fn the_check_of_a_visual_needs_a_page_and_the_machine_s_browser() {
    let root = tempfile::tempdir().unwrap();
    let lays = banda_agents::laying::LaysOut::new();
    let agents = Agents::new(harnesses()).laid_out_by(lays.clone());
    let world = World::new_with(root.path(), agents).await;
    let agent = world.agent();
    let check = |html: &str| {
        world.call(
            agent,
            "agents.preview_visual",
            json!({ "html": html, "width": 9_000 }),
        )
    };
    let empty = check(" ").await.unwrap_err();
    assert_eq!(
        empty.message,
        "A Visual needs its page: a whole HTML document."
    );
    // The machine's browser lays pages out, and no window does: with
    // none given, nothing is checked.
    let alone = check("<p>Hi</p>").await.unwrap_err();
    assert_eq!(alone.code, Code::AppUnavailable);
    assert_eq!(
        alone.message,
        "This Banda has no browser for Agents, which lays a Visual's page out."
    );

    // The browser can ask for setup only in the calling pass's Thread.
    let thread = uuid::Uuid::now_v7();
    lays.by(Arc::new(move |what, _, _, call| {
        assert_eq!(what, "lay_out");
        let call = call.expect("a preview carries its call");
        assert_eq!(call.thread(), Some(thread));
        assert_eq!(call.participant(), agent);
        Box::pin(async { Err(banda_kernel::Refusal::app_unavailable("Setup pending.")) })
    }));
    let caller = Caller::agent(agent.agent().unwrap(), world.project).in_thread(thread);
    let pending = world
        .kernel
        .call(
            caller,
            "agents.preview_visual",
            None,
            None,
            json!({"html":"<p>Hi</p>"}),
        )
        .await
        .unwrap_err();
    assert_eq!(pending.message, "Setup pending.");
}

#[tokio::test]
async fn an_agent_tells_its_person_what_its_turn_ends_with() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let notify = |who, text: &str| world.call(who, "agents.notify", json!({ "text": text }));

    // One line a turn, from its own Agent: the last one is kept.
    let said = notify(agent, "Started the build").await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Kept: your Person sees it")
    );
    notify(agent, " PR #470 is open, CI green ").await.unwrap();
    for text in ["", "two\nlines", &"x".repeat(141)] {
        assert_eq!(notify(agent, text).await.unwrap_err().code, Code::Invalid);
    }
    assert_eq!(
        notify(world.person(), "Hi").await.unwrap_err().code,
        Code::Forbidden
    );

    // The turn that ends carries it, and the list keeps it.
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    let latest = world.threads().await.threads[0].latest.clone().unwrap();
    assert_eq!(latest.note.as_deref(), Some("PR #470 is open, CI green"));

    // With no turn that runs, there is nothing to keep it on.
    assert_eq!(
        notify(agent, "Late").await.unwrap_err().code,
        Code::Conflict
    );
}

#[tokio::test]
async fn an_agent_keeps_its_tasks_plan_and_the_task_carries_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Hello").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let plan = |who, ask: Value| world.call(who, "agents.plan", ask);
    let steps = json!([
        { "text": "Write the ADR", "state": "done" },
        { "text": " Amend it ", "state": "waits", "needs": "Read #1 and say ok" },
        { "text": "Build the engine", "state": "in_progress" },
        { "text": "Try it", "state": "pending" },
    ]);

    // It outlives the turn: the Agent keeps it with none running, and
    // reads it back with no steps.
    let kept = plan(agent, json!({ "steps": steps })).await.unwrap();
    assert_eq!(kept[1]["text"], "Amend it", "a line is trimmed");
    // A step begun is where the Task was then; one to do is nowhere yet.
    let last = world.thread(&thread).await.items.last().unwrap().id;
    assert_eq!(kept[0]["at"], json!(last));
    assert!(kept[3].get("at").is_none());
    assert_eq!(plan(agent, json!({})).await.unwrap(), kept);

    // The Task's view and the list's row carry it, and a fact says it.
    let view = world.thread(&thread).await;
    assert_eq!(json!(view.thread.plan), kept);
    assert_eq!(json!(world.listed(&thread).await.thread.plan), kept);
    // The same Plan again says nothing new.
    plan(agent, json!({ "steps": steps })).await.unwrap();
    let filter = EventFilter {
        module: Some("agents".to_owned()),
        subject: thread.as_str().map(str::to_owned),
        kinds: Some(vec!["thread.planned".to_owned()]),
    };
    let project = world.kernel.project(world.project).await.unwrap();
    let planned = project.events_after(0, filter, usize::MAX).await.unwrap();
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].payload["steps"], kept);

    // A step that waits says what for; only the Task's Agent keeps it.
    let bare = json!({ "steps": [{ "text": "Amend it", "state": "waits" }] });
    assert_eq!(plan(agent, bare).await.unwrap_err().code, Code::Invalid);
    assert_eq!(
        plan(world.person(), json!({})).await.unwrap_err().code,
        Code::Forbidden
    );

    // An empty Plan clears it.
    let none = plan(agent, json!({ "steps": [] })).await.unwrap();
    assert_eq!(none, json!([]));
    assert!(world.thread(&thread).await.thread.plan.is_empty());
}

/// A Plan a turn ended without is said to its Agent before the next
/// message, once, and starts no turn (ADR 0163).
#[tokio::test]
async fn an_agent_reads_once_of_a_plan_its_last_turn_ended_without() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Hello").await;
    let thread = sent["task"].clone();
    let said = async |text: &str| {
        let sent = world.send(Some(&thread), text).await;
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await;
        (view.turns.len(), last_reply(&view))
    };
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let plan = |steps: Value| world.call(agent, "agents.plan", json!({ "steps": steps }));
    let open = json!([
        { "text": "Write the ADR", "state": "done" },
        { "text": "Build the engine", "state": "in_progress" },
    ]);
    let reminded = "Your Task's Plan was not updated in your last turn";

    // Kept after the first turn: the next message says nothing of it.
    plan(open.clone()).await.unwrap();
    let (_, read) = said("what did you read").await;
    assert!(read.ends_with(" read: what did you read"), "{read}");
    // That turn ended without the Plan: the next reads of it, and no
    // turn was started for it.
    let (turns, read) = said("what did you read").await;
    assert!(read.contains(reminded), "{read}");
    assert!(read.ends_with("\n\nwhat did you read"), "{read}");
    assert_eq!(turns, 3, "Banda started no turn of its own");
    // Once: not again until the Agent keeps the Plan.
    let (_, read) = said("what did you read").await;
    assert!(!read.contains(reminded), "{read}");
    // The same Plan said again keeps it, so a turn without it reminds anew.
    plan(open).await.unwrap();
    said("what did you read").await;
    let (_, read) = said("what did you read").await;
    assert!(read.contains(reminded), "{read}");

    // A Plan with every step done asks for nothing.
    let done = json!([{ "text": "Write the ADR", "state": "done" }]);
    plan(done).await.unwrap();
    said("what did you read").await;
    let (_, read) = said("what did you read").await;
    assert!(!read.contains(reminded), "{read}");
}

/// After its Harness summarised the conversation, the next message its
/// Agent reads starts with what its Task still owes, once (#4233).
#[tokio::test]
async fn after_a_summary_the_next_message_says_what_the_task_still_owes_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Hello").await;
    let thread = sent["task"].clone();
    let done = async |sent: &Value| {
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await;
        last_reply(&view)
    };
    done(&sent).await;
    let said = async |text: &str| done(&world.send(Some(&thread), text).await).await;
    let dividers = |view: &ThreadView| {
        let moved = |item: &&Item| matches!(item.body, Body::Moved { .. });
        view.items.iter().filter(moved).count()
    };
    // The fake compacts until a message is sent into its turn: that one
    // is the first it reads after the summary, and it says it back.
    let compacts = async || {
        let before = dividers(&world.thread(&thread).await);
        let sent = world.send(Some(&thread), "doing compact").await;
        world.until(&thread, |v| dividers(v) > before).await;
        world.steer(&thread, "what do you owe").await;
        done(&sent).await
    };
    let owes = "Your conversation was summarised. What your Task still owes";

    // Summarised with nothing owed: nothing is said.
    let read = compacts().await;
    assert!(!read.contains(owes), "{read}");

    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let wait = json!({ "after": "1h", "to": "show Roma the pictures" });
    world.call(agent, "agents.wait", wait).await.unwrap();
    let steps = json!([
        { "text": "Write the ADR", "state": "done" },
        { "text": "Answer the ground lead", "state": "in_progress" },
    ]);
    (world.call(agent, "agents.plan", json!({ "steps": steps })))
        .await
        .unwrap();
    // Not summarised: nothing is said.
    let read = said("what do you owe").await;
    assert!(!read.contains(owes), "{read}");

    let read = compacts().await;
    assert!(read.contains(owes), "{read}");
    assert!(
        read.contains("you meant to: show Roma the pictures."),
        "{read}"
    );
    assert!(
        read.contains("Answer the ground lead (doing now)"),
        "{read}"
    );
    assert!(!read.contains("Write the ADR"), "{read}");
    assert!(read.ends_with("\n\nwhat do you owe."), "{read}");
    // Once: the message after says nothing of it.
    let read = said("what do you owe").await;
    assert!(!read.contains(owes), "{read}");
    // What the Person wrote stays as written.
    let view = world.thread(&thread).await;
    let persons = (view.items.iter()).filter(|item| matches!(item.author, Participant::Person(_)));
    let theirs = persons.map(|item| entries(std::slice::from_ref(item)).concat());
    assert!(theirs.into_iter().all(|said| !said.contains(owes)));
}

#[tokio::test]
async fn an_agent_drafts_an_issue_that_only_its_person_answers() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let draft = |title: &str| {
        world.call(
            agent,
            "agents.draft_issue",
            json!({ "fingerprint": "3124d1bf35ad", "title": title, "body": "## What broke" }),
        )
    };

    // The Agent drafts it in its own Thread; the Person sees a card.
    let said = draft("Tabs break").await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Shown to your Person as a card")
    );
    assert_eq!(draft(" ").await.unwrap_err().code, Code::Invalid);
    let view = world.thread(&thread).await;
    assert_eq!(texts(&view).last().unwrap(), "issue: Tabs break (Drafted)");

    let item = view.items.last().unwrap().id;
    let url = "https://github.com/0x1oceanlabs/banda/issues/412";
    let answer = |who, answer: Value| {
        let mut answer = answer;
        answer["item"] = json!(item);
        world.call(who, "agents.answer_issue", answer)
    };

    // Only the Person answers it, sent as they last wrote it; once.
    let sent = json!({ "state": "sent", "title": "Tabs break, no title", "body": "## What broke", "url": url });
    assert_eq!(
        answer(agent, sent.clone()).await.unwrap_err().code,
        Code::Forbidden
    );
    let unopened = json!({ "state": "opened" });
    assert_eq!(
        answer(world.person(), unopened).await.unwrap_err().code,
        Code::Invalid
    );
    answer(world.person(), sent.clone()).await.unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view).last().unwrap(),
        "issue: Tabs break, no title (Sent)"
    );
    let Body::Issue {
        url: went, body, ..
    } = &view.items.last().unwrap().body
    else {
        panic!("an issue")
    };
    assert_eq!(
        (went.as_deref(), body.as_str()),
        (Some(url), "## What broke")
    );
    assert_eq!(
        answer(world.person(), sent).await.unwrap_err().code,
        Code::Conflict
    );

    // Or the Person does not send it.
    draft("Tabs break").await.unwrap();
    let other = world.thread(&thread).await.items.last().unwrap().id;
    let cancel = json!({ "item": other, "state": "cancelled" });
    world
        .call(world.person(), "agents.answer_issue", cancel)
        .await
        .unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view).last().unwrap(),
        "issue: Tabs break (Cancelled)"
    );

    // Sent to Banda's team, with no GitHub: sent, with no address (ADR
    // 0172).
    draft("Tabs break").await.unwrap();
    let handed = world.thread(&thread).await.items.last().unwrap().id;
    let answer = json!({ "item": handed, "state": "sent" });
    (world.call(world.person(), "agents.answer_issue", answer))
        .await
        .unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(texts(&view).last().unwrap(), "issue: Tabs break (Sent)");
    let Body::Issue { url: none, .. } = &view.items.last().unwrap().body else {
        panic!("an issue")
    };
    assert_eq!(*none, None);

    // About no Problem, it names no fingerprint, and the Task keeps none.
    let idea = json!({ "title": "Let an Agent add a machine", "body": "## What I asked for" });
    world.call(agent, "agents.draft_issue", idea).await.unwrap();
    let view = world.thread(&thread).await;
    let about = matches!(
        &view.items.last().unwrap().body,
        Body::Issue { fingerprint, .. } if fingerprint.is_empty()
    );
    assert!(about, "an issue about no Problem");
    // A fingerprint given blank is a mistake, not an issue about none.
    let blank = json!({ "fingerprint": " ", "title": "Tabs break", "body": "## What broke" });
    let refused = (world.call(agent, "agents.draft_issue", blank))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[test]
fn tool_images_are_kept_as_files_in_order_and_survive_restart() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (thread, view) = world.finish(None, "tool images").await;
            let content = view
                .items
                .iter()
                .find_map(|item| match &item.body {
                    Body::Tool {
                        content,
                        status: ToolStatus::Done,
                        ..
                    } => Some(content),
                    _ => None,
                })
                .expect("the updated tool result");
            assert!(
                matches!(&content[0], ToolContent::Text { text } if text == "Before the screenshot.")
            );
            assert!(
                matches!(&content[2], ToolContent::Text { text } if text.starts_with("Image could not be shown:"))
            );
            assert!(
                matches!(&content[4], ToolContent::Text { text } if text == "After the screenshot.")
            );
            let images: Vec<_> = content
                .iter()
                .filter_map(|part| match part {
                    ToolContent::Image { image } => Some(image.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(images.len(), 2);
            for image in &images {
                let read = world
                    .call(world.person(), "agents.image", json!({"image": image.id}))
                    .await
                    .unwrap();
                assert_eq!(read["mime"], "image/png");
                let bytes = BASE64.decode(read["data"].as_str().unwrap()).unwrap();
                assert_eq!(bytes.len(), image.size as usize);
                assert_eq!(
                    bytes,
                    include_bytes!("../../../../../client/desktop/e2e/shot.png")
                );
                let text = serde_json::to_string(&view).unwrap();
                assert!(
                    !text.contains(read["data"].as_str().unwrap()),
                    "binary payloads stay out of Task snapshots"
                );
            }
            (thread, images[0].id)
        },
        async |world, (thread, image)| {
            let reopened = world.thread(&thread).await;
            assert!(reopened.items.iter().any(|item| matches!(&item.body, Body::Tool { content, .. } if content.iter().any(|part| matches!(part, ToolContent::Image { image: kept } if kept.id == image)))));
            assert!(
                world
                    .call(world.person(), "agents.image", json!({"image":image}))
                    .await
                    .is_ok()
            );
        },
    );
}

#[tokio::test]
async fn a_tool_update_with_images_can_arrive_before_the_start_and_be_forked() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "tool images raw update only").await;
    let image = view
        .items
        .iter()
        .find_map(|item| match &item.body {
            Body::Tool { content, .. } => content.iter().find_map(|part| match part {
                ToolContent::Image { image } => Some(image.clone()),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let turn = view.turns[0].id;
    // The Harness must name a reply to fork its session at that point.
    let (_, named) = world.finish(Some(&thread), "remember screenshots").await;
    let fork_at = named.turns[1].id;
    let fork = world
        .call(world.person(), "agents.fork", json!({"turn":fork_at}))
        .await
        .unwrap();
    world
        .call(world.person(), "agents.rewind", json!({"turn":turn}))
        .await
        .unwrap();
    assert!(
        !world
            .thread(&thread)
            .await
            .items
            .iter()
            .any(|item| matches!(item.body, Body::Tool { .. }))
    );
    let forked = world.thread(&fork["thread"]).await;
    assert!(forked.items.iter().any(|item| matches!(&item.body, Body::Tool {content, ..} if content.iter().any(|part| matches!(part, ToolContent::Image {image: kept} if kept.id == image.id)))));
    assert!(
        world
            .call(world.person(), "agents.image", json!({"image":image.id}))
            .await
            .is_ok()
    );
}
