use super::*;

/// A sub-agent works in a lane of its Thread: the Thread shows
/// where it started, and its calls and words are its own, read with it
/// (ADR 0103, decisions 4 and 8).
#[tokio::test]
async fn a_sub_agents_work_goes_to_its_lane_and_not_into_the_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents".to_owned(),
            anchor(lane),
            "message: The sub-agents said: alpha.".to_owned(),
        ]
    );
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(json!(lane.turn), sent["turn"], "the turn it started in");
    let named = (
        lane.title.as_str(),
        lane.role.as_deref(),
        lane.model.as_deref(),
    );
    assert_eq!(
        named,
        (
            "Read a.txt one line",
            Some("general-purpose"),
            Some("Haiku 5.5")
        )
    );
    assert_eq!(
        (lane.state, lane.why.as_deref(), lane.can_stop, lane.parent),
        (SubagentState::Done, None, false, None)
    );
    assert!(lane.ended.is_some_and(|ended| ended >= lane.started));
    assert_eq!(
        lane.prompt.as_deref(),
        Some("Read a.txt and answer with its first line only.")
    );
    assert_eq!(lane.report.as_deref(), Some("alpha"), "its tools tag cut");

    let own = world.subagent(lane).await;
    assert_eq!(own.thread.to_string(), sent["task"].as_str().unwrap());
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
    assert!(
        own.items
            .iter()
            .all(|item| json!(item.turn) == sent["turn"])
    );
    assert!(own.subagents.is_empty() && view.edits.is_empty());
    // Its rows name it; the Thread's own name none.
    let sql = store_of(root.path());
    let count = |sub: Option<String>| -> i64 {
        let rows = "SELECT count(*) FROM agents_items WHERE sub IS ?1";
        sql.query_row(rows, [sub], |row| row.get(0)).unwrap()
    };
    assert_eq!((count(Some(lane.id.to_string())), count(None)), (2, 3));
}

/// A sub-agent's entry comes where its Harness started it: after what the
/// Agent said before, which it ends, and before what it says after (ADR
/// 0103, decision 7).
#[tokio::test]
async fn a_sub_agent_takes_its_place_in_the_turn_after_what_the_agent_said_before_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let shot = (world.attach(world.person(), "image/png", PNG, Some("shot.png")))
        .await
        .unwrap();
    let sent = world.send_images("sub-agents", &[&shot]).await;
    let view = world
        .until(&sent["task"], |v| {
            !ongoing(v, &sent["turn"]) && lanes_ended(v, 1)
        })
        .await;
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents + 1 image(s)".to_owned(),
            "message: I see 1 image: image/png. ".to_owned(),
            anchor(&view.subagents[0]),
            "message: The sub-agents said: alpha.".to_owned(),
        ]
    );
}

/// Three sub-agents at once each end as their Harness says, in the order
/// it says it, each with its own report (ADR 0103, decision 8).
#[tokio::test]
async fn three_sub_agents_end_in_their_own_order_with_their_reports() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents three", 3).await;
    assert_eq!(
        last_reply(&view),
        "message: The sub-agents said: The schema holds.; src/rows.ts reads them.; alpha."
    );
    for (title, report) in [
        ("Map where [row] keys are read", "src/rows.ts reads them."),
        ("Read a.txt one line", "alpha"),
        ("Review the sidebar.toml schema", "The schema holds."),
    ] {
        let lane = lane(&view, title);
        assert_eq!(lane.state, SubagentState::Done, "{title}");
        assert_eq!(lane.report.as_deref(), Some(report), "{title}");
        let own = world.subagent(lane).await;
        assert_eq!(
            entries(&own.items)[1..],
            [format!("message: {report}")],
            "{title}"
        );
    }
    // Each ends once, as it said it.
    let facts = world.lane_facts().await;
    let ended: Vec<_> = (facts.iter())
        .filter(|(kind, _)| kind == "subagent.ended")
        .map(|(_, fact)| fact["subagent"].clone())
        .collect();
    assert_eq!(ended.len(), 3, "{facts:?}");
    for lane in &view.subagents {
        assert!(ended.contains(&json!(lane.id)));
    }
}

/// A Thread keeps its sub-agents in the order they started, their
/// entries too, whatever order they end in (ADR 0103, decision 10).
#[tokio::test]
async fn sub_agents_keep_the_order_they_started_in() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents three", 3).await;
    let roles: Vec<_> = (view.subagents.iter())
        .map(|lane| lane.role.as_deref().unwrap())
        .collect();
    assert_eq!(roles, ["Explore", "general-purpose", "Reviewer"]);
    let anchors: Vec<_> = view.subagents.iter().map(anchor).collect();
    assert_eq!(texts(&view)[1..4], anchors);
    let facts = world.lane_facts().await;
    let started: Vec<_> = (facts.iter())
        .filter(|(kind, _)| kind == "subagent.started")
        .map(|(_, fact)| fact["subagent"]["id"].clone())
        .collect();
    let ids: Vec<_> = view.subagents.iter().map(|lane| json!(lane.id)).collect();
    assert_eq!(started, ids);
}

/// A sub-agent's Question is its Thread's: the Thread docks it and lists
/// it, its body names the sub-agent that asks, and the answer goes back
/// to the sub-agent's session (ADR 0103, decisions 8 and 28).
#[tokio::test]
async fn a_sub_agents_question_docks_in_its_thread_and_its_answer_reaches_the_child() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, sub) = asked(&view).unwrap();
    let lane = view.subagents[0].clone();
    assert_eq!(sub, Some(lane.id), "its body names who asks");
    assert_eq!(lane.state, SubagentState::Asks);
    let row: Option<String> = (store_of(root.path()).query_row(
        "SELECT sub FROM agents_items WHERE id = ?1",
        [question.to_string()],
        |row| row.get(0),
    ))
    .unwrap();
    assert_eq!(row, None, "an entry of the Task's, not of its lane");
    let listed = world.listed(thread).await;
    let asking: Vec<_> = listed.asking.iter().map(|one| one.item).collect();
    assert_eq!(asking, [question]);
    let own = world.subagent(&lane).await;
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "tool: pnpm vitest (Pending)",
            "question: pnpm vitest (Open)",
        ]
    );

    world.answer(question, "allow-once").await;
    let view = world
        .until(thread, |v| !ongoing(v, &sent["turn"]) && lanes_ended(v, 1))
        .await;
    assert_eq!(view.subagents[0].state, SubagentState::Done);
    let own = world.subagent(&lane).await;
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "tool: pnpm vitest (Done)",
            "question: pnpm vitest (Answered)",
            "message: alpha",
        ],
        "the sub-agent was allowed"
    );
    assert!(world.listed(thread).await.asking.is_empty());
}

/// A sub-agent's Question is something new in its Thread, so it moves the
/// Thread as its Agent's own does, after its turn ended too (#3772).
#[tokio::test]
async fn a_sub_agents_question_moves_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    let question = open_question(&view).unwrap();
    assert_eq!(view.thread.updated_at, question.at);
}

/// A form a sub-agent asks on its own session reaches its Thread, and
/// what the Person fills in reaches the sub-agent.
#[tokio::test]
async fn a_sub_agents_form_reaches_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents form").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, sub) = asked(&view).unwrap();
    assert_eq!(sub, Some(view.subagents[0].id));
    let Some(Body::Question { form: Some(_), .. }) = (view.items.iter())
        .find(|item| item.id == question)
        .map(|item| &item.body)
    else {
        panic!("a form: {:?}", view.items);
    };
    let params =
        json!({ "item": question, "choice": "accept", "values": { "question_0": "Blue" } });
    (world.call(world.person(), "agents.answer", params).await).unwrap();
    let view = world
        .until(thread, |v| !ongoing(v, &sent["turn"]) && lanes_ended(v, 1))
        .await;
    let lane = &view.subagents[0];
    assert_eq!(lane.report.as_deref(), Some("You chose Blue. alpha"));
}

/// A sub-agent that asks after its turn ended keeps its Question open: the
/// Thread lists it, as it asks, and it closes as the sub-agent ends, here
/// as its Harness stops (ADR 0103, decisions 8 and 28).
#[tokio::test]
async fn a_lanes_question_outlives_its_turn_and_closes_when_the_lane_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    let (question, sub) = asked(&view).unwrap();
    assert_eq!(sub, Some(view.subagents[0].id));
    assert_eq!(view.subagents[0].state, SubagentState::Asks);
    let listed = world.listed(thread).await;
    assert_eq!(
        listed.latest.map(|latest| latest.state),
        Some(TurnState::Done)
    );
    let asking: Vec<_> = listed.asking.iter().map(|one| one.item).collect();
    assert_eq!(asking, [question], "the Task asks");

    // The process both share ends: the sub-agent with it, and its Question.
    world.finish(None, "crash").await;
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(lane.why.as_deref(), Some("Fake stopped while it worked."));
    assert!(asked(&view).is_none(), "{:?}", texts(&view));
    assert!(world.listed(thread).await.asking.is_empty());
    let closed = world.facts("question.closed").await;
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].payload["item"], json!(question));
}

/// Files hears the file a sub-agent works on as its own: it stays after
/// the sub-agent's turn ended, while it asks, and goes only as it ends
/// (ADR 0103, decision 8; ADR 0073, decision 9).
#[tokio::test]
async fn a_sub_agents_file_is_heard_as_its_own_until_it_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = (world.kernel)
        .stream(
            world.person(),
            "agents.touching",
            Some(world.project),
            json!({}),
        )
        .await
        .unwrap();
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let piece = next_piece(&mut heard).await;
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let lane = &view.subagents[0];
    let [read] = piece["touched"].as_array().unwrap().as_slice() else {
        panic!("one file: {piece}");
    };
    assert_eq!(
        (&read["thread"], &read["sub"], &read["kind"]),
        (thread, &json!(lane.id), &json!("read"))
    );
    assert!(
        Path::new(read["path"].as_str().unwrap()).ends_with("a.txt"),
        "{read}"
    );

    // Its turn ended, and it asks: its file stays.
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    let stays = tokio::time::timeout(Duration::from_millis(300), heard.recv()).await;
    assert!(stays.is_err(), "{stays:?}");

    // Answered, it ends, and its file goes.
    let (question, _) = asked(&view).unwrap();
    world.answer(question, "allow-once").await;
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    assert_eq!(view.subagents[0].state, SubagentState::Done);
}

/// For a Harness with no modes of its own, a sub-agent's Question is
/// answered by the Thread's mode as it asks, not by its turn's (ADR 0103,
/// decision 28).
#[tokio::test]
async fn a_lanes_question_asks_by_the_threads_mode_now() {
    let root = tempfile::tempdir().unwrap();
    // Its sub-agent asks a while after its turn, once the mode changed.
    let env = [
        ("FAKE_AGENT_NO_MODES", "1"),
        ("FAKE_AGENT_OUTLIVES_BY", "3000"),
    ];
    let harnesses = harnesses_with(&env);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    // In Full access, the Person chooses Supervised before it asks.
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = sent["task"].clone();
    world.until(&thread, |v| !ongoing(v, &sent["turn"])).await;
    world
        .configure(&thread, json!({ "mode": "supervised" }))
        .await;
    let view = world.until(&thread, |v| asked(v).is_some()).await;
    let (question, _) = asked(&view).unwrap();
    world.answer(question, "allow-once").await;
    world.until(&thread, |v| lanes_ended(v, 1)).await;

    // Supervised, the Person chooses Full access before the next asks.
    let sent = world.send(Some(&thread), "sub-agents asks outlive").await;
    world.until(&thread, |v| !ongoing(v, &sent["turn"])).await;
    world
        .configure(&thread, json!({ "mode": "full_access" }))
        .await;
    let view = world.until(&thread, |v| lanes_ended(v, 2)).await;
    let own = world.subagent(&view.subagents[1]).await;
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "tool: pnpm vitest (Done)",
            "message: alpha"
        ],
        "allowed by the mode, with no Question"
    );
    assert_eq!(world.facts("question.asked").await.len(), 1);
}

/// A sub-agent's options and what it used are its own: the Thread's
/// settings, what its Harness offers and its usage stay as they were (ADR
/// 0103, decision 7).
#[tokio::test]
async fn a_sub_agents_options_and_usage_leave_the_threads_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, before) = world.finish(None, "hello").await;
    let (_, view) = world.lanes_end(Some(&thread), "sub-agents", 1).await;
    assert_eq!(view.subagents[0].model.as_deref(), Some("Haiku 5.5"));
    assert_eq!(view.settings, before.settings);
    assert_eq!(view.offer, before.offer);
    assert_eq!(view.usage, before.usage);
}

/// What a sub-agent says after its turn ended goes to its lane, and opens
/// no turn of the Agent's own (ADR 0103, decision 8).
#[tokio::test]
async fn what_a_lane_says_after_its_turn_opens_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents outlive", 1).await;
    assert_eq!(
        last_reply(&view),
        "message: The sub-agents said: general-purpose is still at work."
    );
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Done);
    let ended = lane.ended.unwrap();
    assert!(ended >= view.turns[0].ended.unwrap(), "after its turn");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(view.turns.len(), 1, "no turn of the Agent's own");
    let own = world.subagent(&view.subagents[0]).await;
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
}

/// A sub-agent its Agent starts between turns is the Agent going on by
/// itself: it opens a turn of the Agent's own, which shows where it
/// started, and is its launch turn (ADR 0103, decision 7).
#[tokio::test]
async fn a_sub_agent_started_between_turns_starts_in_a_turn_of_the_agents_own() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let sent = world.send(None, "sub-agents later").await;
    let view = world
        .until(&sent["task"], |v| {
            let settled = (v.turns.iter()).all(|turn| !ongoing(v, &json!(turn.id)));
            v.turns.len() == 2 && settled && lanes_ended(v, 1)
        })
        .await;
    let lane = &view.subagents[0];
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents later".to_owned(),
            "message: The sub-agents said: general-purpose starts later.".to_owned(),
            "notice: Fake went on by itself.".to_owned(),
            anchor(lane),
        ]
    );
    let own = view.turns[1].id;
    assert_eq!(opened(root.path(), &json!(own)).0, "by_itself");
    assert_eq!(lane.turn, own, "its launch turn");
    let anchored = (view.items.iter()).find(|item| matches!(item.body, Body::Subagent { .. }));
    assert_eq!(anchored.and_then(|item| item.turn), Some(own));
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha"))
    );
    assert_eq!(world.facts("subagent.started").await.len(), 1);
}

/// A sub-agent's own sub-agent is a lane under it: it shows in its
/// parent's lane, starts in its root's turn, and is read with its parent
/// (ADR 0103, decision 10).
#[tokio::test]
async fn a_sub_agents_own_sub_agent_is_a_lane_under_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents nested", 2).await;
    let (outer, inner) = (
        lane(&view, "Read a.txt one line"),
        lane(&view, "Find b.txt"),
    );
    assert_eq!(view.subagents[0].id, outer.id, "the outer started first");
    assert_eq!((outer.parent, inner.parent), (None, Some(outer.id)));
    assert_eq!(inner.turn, outer.turn);
    assert_eq!(json!(inner.turn), sent["turn"]);
    let anchors: Vec<_> = (texts(&view).into_iter())
        .filter(|line| line.starts_with("sub-agent: "))
        .collect();
    assert_eq!(anchors, [anchor(outer)], "the Task shows the outer only");
    assert_eq!(
        (inner.role.as_deref(), inner.state),
        (Some("Explore"), SubagentState::Done)
    );
    assert_eq!(inner.report.as_deref(), Some("bravo"));
    assert_eq!(outer.report.as_deref(), Some("alpha"));

    let parent = world.subagent(outer).await;
    assert_eq!(
        entries(&parent.items),
        [
            "tool: Read a.txt (Done)".to_owned(),
            anchor(inner),
            "message: alpha".to_owned()
        ]
    );
    let below: Vec<_> = parent.subagents.iter().map(|lane| lane.id).collect();
    assert_eq!(below, [inner.id]);
    let own = world.subagent(inner).await;
    assert_eq!(
        entries(&own.items),
        ["tool: Read b.txt (Done)", "message: bravo"]
    );
}

/// A sub-agent that fails says why, in its Harness's words, and its
/// turn goes on to its parent's reply (ADR 0103, decision 29).
#[tokio::test]
async fn a_sub_agent_that_fails_says_why_and_its_turn_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents fails", 1).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(
        last_reply(&view),
        "message: The sub-agents said: general-purpose failed."
    );
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Failed);
    assert_eq!(
        lane.why.as_deref(),
        Some("general-purpose could not read a.txt.")
    );
    assert_eq!(lane.report, None);
    let facts = world.lane_facts().await;
    assert_eq!(
        told(&facts, lane).last().map(String::as_str),
        Some("ended failed: general-purpose could not read a.txt.")
    );
}

/// A failed sub-agent moves nothing in the list: its Thread's latest turn
/// and what it asks stay as they were (ADR 0103, decision 29).
#[tokio::test]
async fn a_failed_sub_agent_leaves_the_listed_thread_as_it_was() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "sub-agents").await;
    let listed = world.listed(&thread).await;
    let (sent, view) = world.lanes_end(Some(&thread), "sub-agents fails", 2).await;
    assert_eq!(view.subagents[1].state, SubagentState::Failed);
    let after = world.listed(&thread).await;
    let latest = after.latest.clone().unwrap();
    assert_eq!(json!(latest.turn), sent["turn"]);
    assert_eq!(latest.state, TurnState::Done);
    assert_eq!(latest.reason, None);
    assert!(after.asking.is_empty() && listed.asking.is_empty());
}

/// A sub-agent its Harness resumes, as Claude's SendMessage does, goes on
/// in its lane: one row, one entry, one start, and working again once it
/// ended (ADR 0103, decision 7). What its parent sent it shows where its
/// parent sent it, and among its work, with its words (decision 25).
#[tokio::test]
async fn a_sub_agent_announced_again_goes_on_in_its_lane() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents again", 1).await;
    let lane = &view.subagents[0];
    let anchors = texts(&view)
        .iter()
        .filter(|line| line.starts_with("sub-agent: "))
        .count();
    assert_eq!(anchors, 1);
    assert_eq!(
        messaged(&view.items, lane),
        [Some("Read it once more.".to_owned())]
    );
    assert_eq!(
        world.told_ended(lane, 2).await,
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "ended done",
            "changed can_stop=true state=running",
            "ended done",
        ]
    );
    assert_eq!(
        lane.prompt.as_deref(),
        Some("Read a.txt and answer with its first line only."),
        "only the first brief"
    );
    let view = world.thread(&json!(view.thread.id)).await;
    let lane = &view.subagents[0];
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha"))
    );
    let own = world.subagent(lane).await;
    let wrote = format!("messaged {}: Read it once more.", lane.id);
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "message: alpha",
            &wrote,
            "message: alpha"
        ]
    );
    let rows: i64 =
        (store_of(root.path()).query_row("SELECT count(*) FROM agents_subagents", [], |row| {
            row.get(0)
        }))
        .unwrap();
    assert_eq!(rows, 1);
}

/// A message queued for a sub-agent at work, as Claude's SendMessage is,
/// shows as one with no words where its parent sent it, in place of the
/// call, and nothing in the sub-agent's own lane (ADR 0103, decision 25).
#[tokio::test]
async fn a_message_queued_for_a_sub_agent_at_work_shows_with_no_words() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents queued", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(messaged(&view.items, lane), [None]);
    assert!(
        !texts(&view).iter().any(|line| line.contains("SendMessage")),
        "no call: {:#?}",
        texts(&view)
    );
    let own = world.subagent(lane).await;
    assert!(messaged(&own.items, lane).is_empty());
}

/// A call of a sub-agent's that ends after it went idle is still written
/// in its lane (ADR 0103, step 1: late frames).
#[tokio::test]
async fn a_lanes_call_that_ends_after_its_idle_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = world.lanes_end(None, "sub-agents late", 1).await;
    let mut tries = 0;
    let own = loop {
        let view = world.thread(&sent["task"]).await;
        let own = world.subagent(&view.subagents[0]).await;
        if entries(&own.items).first().map(String::as_str) == Some("tool: Read a.txt (Done)")
            || tries == 500
        {
            break own;
        }
        tries += 1;
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert_eq!(own.subagent.state, SubagentState::Done);
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
}

/// A sub-agent's calls change nothing of its record: only its state, and
/// what its Harness says of it, its brief and its model, write
/// `subagent.changed` (ADR 0103, decision 8).
#[tokio::test]
async fn a_sub_agents_calls_write_no_subagent_changed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents edit asks late").await;
    let view = world.until(&sent["task"], |v| asked(v).is_some()).await;
    world.answer(asked(&view).unwrap().0, "allow-once").await;
    let view = world
        .until(&sent["task"], |v| {
            !ongoing(v, &sent["turn"]) && lanes_ended(v, 1)
        })
        .await;
    let lane = &view.subagents[0];
    let own = world.subagent(lane).await;
    let calls = (own.items.iter())
        .filter(|item| matches!(item.body, Body::Tool { .. }))
        .count();
    assert_eq!(calls, 3, "{:?}", entries(&own.items));
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "changed state=asks",
            "changed state=running",
            "ended done",
        ]
    );
}

/// The same state said again writes nothing: Codex says `running` twice
/// (ADR 0103, decision 8).
#[tokio::test]
async fn duplicate_running_updates_write_no_fact() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents codex three", 3).await;
    let facts = world.lane_facts().await;
    for lane in &view.subagents {
        let states: Vec<_> = (told(&facts, lane).into_iter())
            .filter(|said| said.contains("state="))
            .collect();
        assert!(states.is_empty(), "{}: {states:?}", lane.title);
    }
}

/// Codex announces a sub-agent with no state, then says `running` twice,
/// then that it can be stopped: it works from its start, and only what
/// changed is written, its Stop and its model (ADR 0103, decision 8).
#[tokio::test]
async fn a_codex_sub_agent_announced_without_a_state_works_and_its_repeated_updates_write_nothing()
{
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents codex", 1).await;
    let lane = &view.subagents[0];
    let facts = world.lane_facts().await;
    assert_eq!(
        told(&facts, lane),
        [
            "started",
            "changed model=6 Luna",
            "changed can_stop=true",
            "ended done"
        ]
    );
    let started = &facts[0].1["subagent"];
    assert_eq!(
        (&started["state"], &started["can_stop"], started.get("role")),
        (&json!("running"), &json!(false), None)
    );
    assert_eq!((lane.state, lane.can_stop), (SubagentState::Done, false));
    assert_eq!(lane.report.as_deref(), Some("alpha"), "its last reply");
}

/// Codex's `wait` for its sub-agents is its parent's own call, in the
/// Thread (ADR 0103, decision 8).
#[tokio::test]
async fn codexs_wait_stays_the_parents_own_call() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents codex", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents codex".to_owned(),
            anchor(lane),
            "tool: wait (Done)".to_owned(),
            "message: The sub-agents said: alpha.".to_owned(),
        ]
    );
    let own = world.subagent(lane).await;
    assert!(
        entries(&own.items)
            .iter()
            .all(|line| !line.starts_with("tool: wait")),
        "{:?}",
        entries(&own.items)
    );
}

/// What a Codex sub-agent used is its own: the Thread's usage stays.
#[tokio::test]
async fn a_codex_childs_usage_leaves_the_thread_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, before) = world.finish(None, "hello").await;
    let (_, view) = world.lanes_end(Some(&thread), "sub-agents codex", 1).await;
    assert_eq!(view.usage, before.usage);
    assert_eq!(view.offer, before.offer);
}

/// A sub-agent in the background sends only its launch receipt to its
/// parent: its report is its own last reply (ADR 0103, decision 8).
#[tokio::test]
async fn a_background_sub_agents_report_is_its_last_words() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents background", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.report.as_deref(), Some("alpha"));
    let facts = world.lane_facts().await;
    assert!(
        facts
            .iter()
            .all(|(_, fact)| !fact.to_string().contains("Async agent launched")),
        "{facts:?}"
    );
    assert_eq!(
        texts(&view)[1..],
        [
            anchor(lane),
            "message: Started it in the background.".to_owned(),
            "message: The sub-agents said: alpha.".to_owned()
        ]
    );
}

/// A report to its parent that comes after a sub-agent went idle changes
/// its report only when its words differ from what it was given at its
/// end (ADR 0103, decision 8).
#[tokio::test]
async fn a_reply_after_the_end_changes_the_report_only_when_its_words_differ() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents", 1).await;
    let lane = &view.subagents[0];
    // Its `:reply` comes after it went idle, the words of its last reply.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(view.subagents[0].report.as_deref(), Some("alpha"));
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "ended done",
        ]
    );
    let ended = world.facts("subagent.ended").await;
    assert_eq!(ended[0].payload["report"], "alpha");

    // One that says more than its last reply is its report from then on.
    let (_, view) = world
        .lanes_end(Some(&sent["task"]), "sub-agents reworded", 2)
        .await;
    let lane = &view.subagents[1];
    let reported = "alpha, the first line of a.txt";
    let view = world
        .until(&sent["task"], |v| {
            v.subagents[1].report.as_deref() == Some(reported)
        })
        .await;
    assert_eq!(view.subagents[1].state, SubagentState::Done);
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started".to_owned(),
            "changed prompt=Read a.txt and answer with its first line only.".to_owned(),
            "changed model=Haiku 5.5".to_owned(),
            "ended done".to_owned(),
            format!("changed report={reported}"),
        ]
    );
    let ended = world.facts("subagent.ended").await;
    assert_eq!(
        ended[1].payload["report"], "alpha",
        "its last reply, at its end"
    );
}

/// A sub-agent's report is its last `:reply`, its tools tag cut, when one
/// comes before it goes idle: not its own last reply, whose words differ
/// (ADR 0103, decision 8).
#[tokio::test]
async fn a_reply_before_the_end_is_the_report_and_not_its_last_words() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents early", 1).await;
    let lane = &view.subagents[0];
    let reported = "alpha, the first line of a.txt";
    assert_eq!(lane.report.as_deref(), Some(reported));
    let own = world.subagent(lane).await;
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
    let ended = world.facts("subagent.ended").await;
    assert_eq!(ended[0].payload["report"], reported, "at its end");
    let told = told(&world.lane_facts().await, lane);
    assert_eq!(
        told.last().map(String::as_str),
        Some("ended done"),
        "{told:?}"
    );
}

/// A state its Harness cannot say loses a sub-agent, and a state it says
/// later undoes that (ADR 0103, decision 3).
#[tokio::test]
async fn an_unknown_state_loses_a_lane_until_it_says_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents unknown").await;
    let done = |v: &ThreadView| {
        v.subagents
            .iter()
            .any(|one| one.state == SubagentState::Done)
    };
    let view = world.until(&sent["task"], done).await;
    let lane = &view.subagents[0];
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "ended lost: Fake cannot say how it goes.",
            "changed can_stop=true state=running",
            "ended done",
        ]
    );
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (SubagentState::Done, None)
    );
    assert_eq!(lane.report.as_deref(), Some("alpha"));
}
