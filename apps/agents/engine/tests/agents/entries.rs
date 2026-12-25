use super::*;

#[tokio::test]
async fn the_diff_s_turn_is_what_the_turn_s_tool_calls_changed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "edit the notes").await;
    world.finish(Some(&thread), "just answer").await;
    let listed = world
        .call(
            world.person(),
            "agents.changes",
            json!({ "thread": thread }),
        )
        .await
        .unwrap();
    assert_eq!(listed["turns"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["turns"][0]["said"], "edit the notes");
    assert_eq!(listed["turns"][0]["n"], 1);
    assert_eq!(listed["files"], json!([]));

    let turn = listed["turns"][0]["turn"].clone();
    let one = world
        .call(
            world.person(),
            "agents.changes",
            json!({ "thread": thread, "turn": turn }),
        )
        .await
        .unwrap();
    assert_eq!(
        one["files"],
        json!([{ "path": "/work/notes.md", "old": "one\ntwo\nthree\n", "new": "one\n2\nthree\nfour\n" }])
    );
    let gone = world
        .call(
            world.person(),
            "agents.changes",
            json!({ "thread": banda_kernel::ProjectId::new() }),
        )
        .await;
    assert_eq!(gone.unwrap_err().code, Code::NotFound);
}

/// The latest page says the whole Task's turns; a page before it carries
/// its entries alone, as its window has the rest (#5307).
#[tokio::test]
async fn a_page_before_the_latest_carries_its_entries_and_not_the_tasks_turns() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "first").await;
    world.finish(Some(&thread), "second").await;
    let read = |ask| world.call(world.person(), "agents.task", ask);
    let latest = read(json!({ "thread": thread, "latest": 1 }))
        .await
        .unwrap();
    assert_eq!(latest["turns"].as_array().unwrap().len(), 2, "{latest}");
    let before = &latest["earlier"];
    let page = read(json!({ "thread": thread, "latest": 200, "before": before }))
        .await
        .unwrap();
    assert_eq!(page["items"][0]["body"]["text"], "first", "{page}");
    assert_eq!(page["turns"], json!([]));
    assert_eq!(page.get("earlier"), None);
    let entry = read(json!({ "thread": thread, "entry": before }))
        .await
        .unwrap();
    assert_eq!(entry["items"].as_array().unwrap().len(), 1, "{entry}");
    assert_eq!(entry["turns"], json!([]), "one entry, and no list");
    // A window that joins turns has each page's own (#5307), and with no
    // `latest` nothing of it changes.
    let own = |ask: Value| async {
        let page = read(ask).await.unwrap();
        let turns = page["turns"].as_array().unwrap().clone();
        turns
            .into_iter()
            .map(|turn| turn["id"].clone())
            .collect::<Vec<_>>()
    };
    let ids = [&latest["turns"][0]["id"], &latest["turns"][1]["id"]];
    let joins = json!({ "thread": thread, "latest": 200, "before": before, "joins_turns": true });
    assert_eq!(own(joins).await, [ids[0].clone()]);
    let joins = json!({ "thread": thread, "entry": before, "joins_turns": true });
    assert_eq!(own(joins).await, [Value::Null; 0]);
    let joins = json!({ "thread": thread, "joins_turns": true });
    assert_eq!(own(joins).await, ids.map(Clone::clone));
    // With no `latest` it is no page: the Task whole, its turns too.
    let whole = read(json!({ "thread": thread, "before": before }))
        .await
        .unwrap();
    assert_eq!(whole["turns"], latest["turns"], "{whole}");
}

#[tokio::test]
async fn agents_subagent_answers_not_found_for_an_unknown_lane() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "edit the notes").await;
    let read = world
        .call(world.person(), "agents.task", json!({ "thread": thread }))
        .await
        .unwrap();
    assert!(
        read.get("subagents").is_none() && read.get("edits").is_none(),
        "a Task with none reads as before: {read}"
    );
    let unknown = world
        .call(
            world.person(),
            "agents.subagent",
            json!({ "subagent": SubagentId::new() }),
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.code, Code::NotFound);
    assert_eq!(unknown.message, "There is no such sub-agent.");
}

/// A Thread's lanes, kept in its Project's database by hand as the engine
/// will keep them, as its methods read them: the view lists them and
/// their edits, the changes count those in the lane's launch turn, and
/// fork and rewind wait while one works (ADR 0103, decisions 8 and 21).
#[tokio::test]
async fn a_threads_lanes_are_read_with_it_and_fork_and_rewind_wait_for_them() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "remember apples").await;
    let turn = view.turns[0].id;
    let (lane, nested) = (SubagentId::new(), SubagentId::new());
    let (anchor, edit, inner) = (ItemId::new(), ItemId::new(), ItemId::new());

    let sql =
        rusqlite::Connection::open(project_data(root.path()).join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    // Each entry as the Agent's reply of that turn: its author, its time.
    let item = |id: ItemId, body: &Body, sub: Option<SubagentId>| {
        sql.execute(
            "INSERT INTO agents_items (id, thread, turn, author, at, body, sub)
             SELECT ?1, thread, turn, author, at, ?2, ?3 FROM agents_items
             WHERE turn = ?4 AND sub IS NULL ORDER BY rowid DESC LIMIT 1",
            rusqlite::params![id, serde_json::to_string(body).unwrap(), sub, turn],
        )
        .unwrap();
    };
    let kept = |id: SubagentId, parent: Option<SubagentId>, item: ItemId, state: &str| {
        sql.execute(
            "INSERT INTO agents_subagents (id, thread, turn, parent, item, title, state, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'Read the notes', ?6, 1)",
            rusqlite::params![id, thread.as_str().unwrap(), turn, parent, item, state],
        )
        .unwrap();
    };
    item(anchor, &Body::Subagent { subagent: lane }, None);
    kept(lane, None, anchor, "running");
    let changed = Body::Tool {
        about: None,
        title: "Edit notes.md".into(),
        tool: ToolKind::Edit,
        status: ToolStatus::Done,
        content: vec![ToolContent::Diff {
            path: "/work/notes.md".into(),
            old: Some("one\n".into()),
            new: "two\n".into(),
        }],
        output: None,
        more: false,
    };
    item(edit, &changed, Some(lane));
    item(inner, &Body::Subagent { subagent: nested }, Some(lane));
    kept(nested, Some(lane), inner, "done");

    let view = world.thread(&thread).await;
    let lanes: Vec<_> = view.subagents.iter().map(|one| one.id).collect();
    assert_eq!(lanes, [lane, nested], "every lane, nested ones too");
    assert_eq!(
        view.edits.iter().map(|one| one.id).collect::<Vec<_>>(),
        [edit]
    );
    assert!(
        (view.items.iter()).all(|one| one.id != edit && one.id != inner),
        "a lane's work stays out of the Task"
    );
    assert!(view.items.iter().any(|one| one.id == anchor));
    assert!(
        (view.turns.iter()).all(|one| !one.can.fork && !one.can.rewind),
        "{:?}",
        view.turns
    );

    let refused = (world.call(world.person(), "agents.fork", json!({ "turn": turn })))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(
        refused.message,
        "The Task can be forked once its sub-agents end."
    );
    let refused = (world.call(world.person(), "agents.rewind", json!({ "turn": turn })))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(
        refused.message,
        "The Task can go back once its sub-agents end."
    );
    let refused = (world.call(world.person(), "agents.may_rewind", json!({ "turn": turn })))
        .await
        .unwrap_err();
    assert_eq!(
        refused.code,
        Code::Conflict,
        "asked first, it says the same"
    );

    // The lane's edit counts in the turn it started in.
    let changes = |turn: Option<TurnId>| {
        world.call(
            world.person(),
            "agents.changes",
            json!({ "thread": thread, "turn": turn }),
        )
    };
    let listed = changes(None).await.unwrap();
    assert_eq!(listed["turns"][0]["turn"], json!(turn), "{listed}");
    assert_eq!(listed["turns"][0]["n"], 1);
    let one = changes(Some(turn)).await.unwrap();
    assert_eq!(
        one["files"],
        json!([{ "path": "/work/notes.md", "old": "one\n", "new": "two\n" }])
    );

    let read = (world.call(
        world.person(),
        "agents.subagent",
        json!({ "subagent": lane }),
    ))
    .await
    .unwrap();
    assert_eq!(read["thread"], thread);
    assert_eq!(read["subagent"]["id"], json!(lane));
    assert_eq!(read["subagent"]["state"], "running");
    let ids = |list: &Value| -> Vec<Value> {
        (list.as_array().unwrap().iter())
            .map(|one| one["id"].clone())
            .collect()
    };
    assert_eq!(ids(&read["items"]), [json!(edit), json!(inner)]);
    assert_eq!(ids(&read["subagents"]), [json!(nested)]);

    // Once it ends, the Thread forks, its lanes with it under IDs of
    // their own.
    sql.execute(
        "UPDATE agents_subagents SET state = 'done', ended_at = 2 WHERE id = ?1",
        rusqlite::params![lane],
    )
    .unwrap();
    let view = world.thread(&thread).await;
    assert!(view.turns.iter().all(|one| one.can.fork && one.can.rewind));
    let forked = (world.call(world.person(), "agents.fork", json!({ "turn": turn })))
        .await
        .unwrap();
    let fork = world.thread(&forked["thread"]).await;
    assert_eq!(fork.subagents.len(), 2);
    assert!(fork.subagents.iter().all(|one| !lanes.contains(&one.id)));
    assert_eq!(fork.edits.len(), 1);
    assert_ne!(fork.edits[0].id, edit);

    // Asked only whether it may go back, it says so; it is a read, which
    // changes nothing.
    (world.call(world.person(), "agents.may_rewind", json!({ "turn": turn })))
        .await
        .unwrap();
    // Back to before its message, its lanes go with its turn.
    (world.call(world.person(), "agents.rewind", json!({ "turn": turn })))
        .await
        .unwrap();
    let view = world.thread(&thread).await;
    assert!(view.turns.is_empty() && view.subagents.is_empty() && view.edits.is_empty());
}

#[tokio::test]
async fn the_list_says_how_many_lines_the_latest_turn_that_ended_changed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // The notes go from one, two, three to one, 2, three, four.
    let (thread, _) = world.finish(None, "edit the notes").await;
    let lines = |listed: banda_agents::model::ListedThread| {
        listed
            .changed_lines
            .map(|lines| (lines.added, lines.removed))
    };
    assert_eq!(lines(world.listed(&thread).await), Some((2, 1)));
    let ended = world.facts("turn.ended").await;
    assert_eq!(
        ended[0].payload["changed_lines"],
        json!({ "added": 2, "removed": 1 }),
        "the fact a window's list follows carries it"
    );

    // A turn that changed no file says none.
    world.finish(Some(&thread), "just answer").await;
    assert_eq!(lines(world.listed(&thread).await), None);
    let ended = world.facts("turn.ended").await;
    assert!(ended.last().unwrap().payload.get("changed_lines").is_none());
}

#[tokio::test]
async fn a_tool_call_shows_its_diff_and_what_its_command_printed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "edit the notes").await;
    let Body::Tool { content, .. } = last_tool(&view) else {
        unreachable!()
    };
    assert_eq!(
        content,
        &[ToolContent::Diff {
            path: "/work/notes.md".into(),
            old: Some("one\ntwo\nthree\n".into()),
            new: "one\n2\nthree\nfour\n".into(),
        }]
    );

    let (_, view) = world.finish(Some(&thread), "run the tests").await;
    let Body::Tool {
        status,
        content,
        output,
        ..
    } = last_tool(&view)
    else {
        unreachable!()
    };
    assert_eq!(
        (*status, content.as_slice()),
        (ToolStatus::Done, &[ToolContent::Terminal][..])
    );
    let output = output.as_ref().expect("what it printed");
    assert_eq!(output.text, "test one ... ok\ntest two ... ok\n");
    let exited = Exit {
        code: Some(0),
        signal: None,
    };
    assert_eq!((output.exit.as_ref(), output.cut), (Some(&exited), false));

    // Claude Code sends it all at the end, and may not know how it ended.
    // Its title is the command, and what it does is its own words.
    let (_, view) = world.finish(Some(&thread), "run them at once").await;
    let Body::Tool {
        title,
        about,
        content,
        output,
        ..
    } = last_tool(&view)
    else {
        unreachable!()
    };
    assert_eq!(title, "cd /tmp/app && pnpm test");
    assert_eq!(about.as_deref(), Some("Run the tests"));
    assert_eq!(content, &[ToolContent::Terminal]);
    let output = output.as_ref().expect("what it printed");
    assert_eq!(output.text, "test one ... ok\ntest two ... ok\n");
    assert_eq!(output.exit, Some(Exit::default()));
    let reply = view.items.last().expect("the reply");
    assert!(
        matches!(&reply.body, Body::Message { text, .. } if text == "The tests passed."),
        "the reply after a tool call is a message of its own: {reply:?}"
    );

    let (_, view) = world.finish(Some(&thread), "run them loud").await;
    let Body::Tool { output, .. } = last_tool(&view) else {
        unreachable!()
    };
    let output = output.as_ref().expect("what it printed");
    assert_eq!(output.text.len(), 4 << 20, "the Task keeps the start");
    assert!(output.cut && output.text.starts_with("     0 "));
    assert_eq!(output.exit.as_ref().and_then(|e| e.code), Some(0));
}

#[tokio::test]
async fn an_agents_plan_is_one_item_that_follows_its_steps() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "work in steps").await;
    assert_eq!(
        texts(&view)[1..],
        ["plan: 3 steps", "message: All three steps are done."]
    );
    let Body::Plan { steps } = &view.items[1].body else {
        unreachable!()
    };
    assert!(
        steps.iter().all(|s| s.state == StepState::Done),
        "{steps:?}"
    );
    let usage = view.usage.expect("what it used");
    assert_eq!((usage.used, usage.size), (52_000, 200_000));
    let cost = usage.cost.expect("what it cost");
    assert_eq!(
        (cost.amount.as_f64(), cost.currency.as_str()),
        (Some(0.25), "USD")
    );

    let (_, view) = world.finish(Some(&thread), "work in steps again").await;
    let plans = texts(&view)
        .iter()
        .filter(|t| t.starts_with("plan"))
        .count();
    assert_eq!(plans, 2, "each turn's plan is its own");
}

#[tokio::test]
async fn a_cleared_plan_shows_no_steps_and_none_is_made_for_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "work in steps, then clear").await;
    assert_eq!(texts(&view)[1], "plan: 0 steps");
    let (_, view) = world.finish(Some(&thread), "clear the plan").await;
    assert_eq!(texts(&view)[4..], ["message: Nothing to plan."]);
}

#[tokio::test]
async fn a_new_message_id_starts_a_new_message() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "say it twice").await;
    assert_eq!(
        texts(&view)[1..],
        ["message: First. Still first.", "message: Second."]
    );
}

#[tokio::test]
async fn what_the_agent_used_between_turns_reaches_the_thread_at_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "stop for later").await;
    let view = world
        .until(&thread, |v| {
            v.usage.as_ref().map(|u| u.used) == Some(150_000)
        })
        .await;
    assert_eq!(view.turns.len(), 1, "what it used opens no turn");
}

#[tokio::test]
async fn the_slash_commands_and_skills_a_harness_says_on_opening_reach_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "hello").await;
    // Its own, then Banda's (#4733).
    assert_eq!(slash_commands(&view), ["review", "compact", "clear"]);
    let review = &view.offer.slash_commands[0];
    assert_eq!(review.description, "Review the changes so far");
    assert_eq!(review.hint.as_deref(), Some("what to look at"));
    assert_eq!(view.offer.slash_commands[1].hint, None);
    let [explain] = &view.offer.skills[..] else {
        panic!("one skill: {:?}", view.offer.skills)
    };
    assert_eq!(explain.name, "explain", "its skill, named without the `$`");
    assert_eq!(explain.description, "Explain the code it is pointed at");
}

/// Claude Code says its skills as slash commands: one is a skill where
/// its `SKILL.md` is, and named with `$` it runs as Claude Code runs one,
/// `/name` starting the last text block (issue #149).
#[tokio::test]
async fn a_slash_command_with_a_skill_file_is_a_skill_that_runs_named_anywhere() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let project = world.kernel.project(world.project).await.unwrap();
    let skill = project.folder().join(".claude/skills/review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: review\n---\n").unwrap();
    let (thread, view) = world.finish(None, "please $review the blocks").await;
    assert_eq!(
        slash_commands(&view),
        ["review", "compact", "clear"],
        "still under `/`"
    );
    let skills: Vec<&str> = view.offer.skills.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(skills, ["review", "explain"], "in the order it says them");
    assert_eq!(
        texts(&view)[1..],
        ["message: Blocks: [please /review the blocks] [/review the blocks]"]
    );
    // A skill of Codex's own is not a slash command: its text goes as it is.
    let (_, view) = world.finish(Some(&thread), "$explain the blocks").await;
    assert_eq!(
        texts(&view)[3..],
        ["message: Blocks: [$explain the blocks]"]
    );
}

#[tokio::test]
async fn a_slash_command_learned_mid_reply_leaves_the_reply_whole() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "learn a new command").await;
    assert_eq!(texts(&view)[1..], ["message: Before and after."]);
    assert_eq!(
        slash_commands(&view),
        ["review", "compact", "init", "clear"]
    );
}
