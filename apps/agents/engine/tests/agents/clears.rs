use super::*;

/// `/clear` alone clears what the Task's Agent remembers, whatever its
/// Harness, which is asked nothing: the log stays, the next message goes to
/// a new session that reads none of it, and what was said before cannot be
/// forked or gone back to, as no session holds it (#4733).
#[tokio::test]
async fn a_cleared_conversation_is_forgotten_and_still_read() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let (_, view) = world.finish(Some(&thread), "/clear").await;
    let (apples, cleared) = (&view.turns[0], &view.turns[1]);
    assert_eq!(cleared.state, TurnState::Done, "{:?}", cleared.reason);
    let said = texts(&view);
    assert_eq!(
        said[..3],
        [
            "message: remember apples",
            "message: I will remember apples.",
            "message: /clear"
        ]
    );
    assert!(said[3].contains("cleared: true"), "{said:?}");
    assert_eq!(said.len(), 4, "{said:?}");
    // Neither forks, and only the first is gone back to: before it, a
    // session starts anew.
    assert!(!apples.can.fork && apples.can.rewind, "{apples:?}");
    assert!(!cleared.can.fork && !cleared.can.rewind, "{cleared:?}");
    for (method, turn) in [
        ("agents.fork", apples),
        ("agents.fork", cleared),
        ("agents.rewind", cleared),
    ] {
        let refused = world.on_turn(method, &json!(turn.id)).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{method}");
    }

    let (_, view) = (world.finish(Some(&thread), "what do you remember")).await;
    assert_eq!(last_reply(&view), "message: I remember: .");
    let dividers = |view: &ThreadView| {
        let all = texts(view);
        all.iter().filter(|text| text.starts_with("moved:")).count()
    };
    assert_eq!(dividers(&view), 1, "said once: {:?}", texts(&view));
    // Nor is the Agent told where to read it.
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(read, "what did you read");

    // Past the clear all is as in any Task: it goes back to its first
    // message there, and to nothing said before the clear.
    let view = world.thread(&thread).await;
    let first = &view.turns[2];
    assert!(first.can.fork && first.can.rewind, "{first:?}");
    (world.on_turn("agents.rewind", &json!(first.id)).await).unwrap();
    let (_, view) = (world.finish(Some(&thread), "what do you remember")).await;
    assert_eq!(last_reply(&view), "message: I remember: .");
    assert!(!view.turns[0].can.fork, "{:?}", view.turns[0]);
    // Nor can a fork reach what its source forgot.
    let (_, view) = world.finish(Some(&thread), "remember plums").await;
    let forked = world.on_turn("agents.fork", &json!(view.turns[3].id)).await;
    let fork = world.thread(&forked.unwrap()["thread"]).await;
    let forks: Vec<_> = fork.turns.iter().map(|turn| turn.can.fork).collect();
    assert_eq!(forks, [false, false, true, true]);
    let (_, view) = (world.finish(Some(&json!(fork.thread.id)), "what do you remember")).await;
    assert_eq!(last_reply(&view), "message: I remember: plums.");
}

/// A Task whose Agent waits for this one's turn is told nothing of a clear,
/// in which this one's Agent did nothing, and waits on for its next (#4733).
#[tokio::test]
async fn a_clear_ends_no_wait_of_another_task() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (waiter, view) = world.finish(None, "hello").await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let on = json!({ "task": thread });
    (world.call(agent_of(&view), "agents.wait", on).await).unwrap();
    world.finish(Some(&thread), "/clear").await;
    world.finish(Some(&thread), "remember plums").await;
    let told = world.until(&waiter, settled(2)).await;
    let news = agent_reads(&told);
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(news[0].contains("I will remember plums."), "{news:?}");
}

/// Sent into a turn that runs, `/clear` waits for its end, never told to
/// the Agent as a word into its work, and what is sent after it waits
/// behind it: it goes to the new session (#4733).
#[tokio::test]
async fn a_clear_sent_into_a_turn_waits_for_its_end_and_what_follows_behind_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let slow = world.send(Some(&thread), "slow please").await;
    let never = world.send(Some(&thread), "never read").await;
    (world.until(&thread, |v| {
        state(v, &slow["turn"]) == Some(TurnState::Running)
    }))
    .await;
    world.on_turn("agents.stop", &never["turn"]).await.unwrap();
    // As a message that waits is changed, so is what the next one does.
    let clear = world.send(Some(&thread), "hello").await;
    for (text, now) in [("/clear", "stopping"), ("hello", "joins")] {
        let edit = json!({ "turn": clear["turn"], "text": text });
        (world.call(world.person(), "agents.edit", edit).await).unwrap();
        let can = world.events_of(&thread, "thread.can").await;
        assert_eq!(can.last().unwrap()["now"], now, "{text}");
    }
    world
        .on_turn("agents.withdraw", &clear["turn"])
        .await
        .unwrap();
    let clear = world.steer(&thread, "/clear").await;
    assert_ne!(clear["turn"], slow["turn"], "a turn of its own");
    let view = world.thread(&thread).await;
    assert_eq!(view.now, Some(Now::Stopping), "no message joins");
    let after = world.steer(&thread, "what do you remember").await;
    assert_ne!(after["turn"], slow["turn"], "behind the clear");

    let view = world.ended(&after).await;
    for turn in [&slow, &clear, &after] {
        assert_eq!(state(&view, &turn["turn"]), Some(TurnState::Done));
    }
    assert_eq!(last_reply(&view), "message: I remember: .");
    let said = texts(&view);
    let at = |start: &str| said.iter().rposition(|text| text.starts_with(start));
    assert!(at("message: /clear") < at("moved: "), "{said:?}");
    assert!(
        at("moved: ") < at("message: what do you remember"),
        "{said:?}"
    );
    // Of those from before it only the first is gone back to, where a
    // session starts anew; the one that never ran is not.
    let rewinds: Vec<_> = (view.turns.iter())
        .filter(|turn| turn.state != TurnState::Withdrawn)
        .map(|turn| turn.can.rewind)
        .collect();
    assert_eq!(rewinds, [true, false, false, false, true]);
    let refused = world.on_turn("agents.rewind", &never["turn"]).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    // The window hears it with a fact, which names them once.
    let can = world.events_of(&thread, "thread.can").await;
    let said: Vec<_> = (can.iter().filter_map(|can| can.get("forgotten"))).collect();
    let gone: Vec<_> = (view.turns.iter().filter(|turn| turn.forgotten))
        .map(|turn| turn.id)
        .collect();
    assert_eq!(said, [&json!(gone)]);
    assert!(gone.contains(&serde_json::from_value(clear["turn"].clone()).unwrap()));
}

/// Not cleared while a sub-agent works, whose session it is too: and what
/// was sent after it, meant for a new one, waits for its Person.
#[tokio::test]
async fn a_clear_refused_as_sub_agents_work_holds_what_was_sent_after_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive background").await;
    let thread = &sent["task"];
    let clear = world.send(Some(thread), "/clear").await;
    let after = world.send(Some(thread), "hello").await;
    let view = world.ended(&clear).await;
    let refused = (view.turns.iter()).find(|turn| json!(turn.id) == clear["turn"]);
    assert_eq!(
        refused.unwrap().reason.as_deref(),
        Some("The conversation can be cleared once its sub-agents end.")
    );
    assert!(view.held && !view.turns.iter().any(|turn| turn.forgotten));
    assert_eq!(state(&view, &after["turn"]), Some(TurnState::Queued));
}

/// A session lost after a clear: its Agent is told where to read what was
/// said, and to leave alone what its Person cleared.
#[cfg(unix)]
#[test]
fn a_session_lost_after_a_clear_is_told_to_read_nothing_from_before_it() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses_with(&[("FAKE_AGENT_FORGETS", "1")])),
        async |world| {
            let (thread, _) = world.finish(None, "remember apples").await;
            world.finish(Some(&thread), "/clear").await;
            let (_, view) = world.finish(Some(&thread), "remember plums").await;
            // A fork knows it too, its session lost as well.
            let fork = world.on_turn("agents.fork", &json!(view.turns[2].id)).await;
            let fork = fork.unwrap()["thread"].clone();
            world.finish(Some(&fork), "remember pears").await;
            [thread, fork]
        },
        async |world, threads| {
            for thread in threads {
                let (_, read) = ask_read(world, &thread).await;
                assert!(read.starts_with("Your session started afresh"), "{read}");
                let only = "Your Person cleared this conversation with `/clear`: read nothing \
                            from before the last one.";
                assert!(read.contains(only), "{read}");
            }
        },
    );
}

/// Nor while the Agent does something by itself, which closing its session
/// would cut off: its Person waits for it, or stops it first.
#[tokio::test]
async fn a_clear_while_the_agent_goes_on_by_itself_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let thread = &sent["task"];
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    let clear = world.steer(thread, "/clear").await;
    let view = world.ended(&clear).await;
    let refused = (view.turns.iter()).find(|turn| json!(turn.id) == clear["turn"]);
    assert_eq!(
        refused.unwrap().reason.as_deref(),
        Some("Its Agent went on by itself. Stop it, or send /clear again once it ended.")
    );
    assert!(!view.turns.iter().any(|turn| turn.forgotten));
    // Refused before it started, it took over nothing of the Agent's.
    assert_eq!(state(&view, &own), Some(TurnState::Running));
}

/// Only a Person's own words clear: not a message of theirs an Agent made
/// into the command as it waited.
#[tokio::test]
async fn a_message_an_agent_changed_to_the_command_clears_nothing() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let slow = world.send(Some(&thread), "slow please").await;
    let waits = world.send(Some(&thread), "hello").await;
    let edit = json!({ "turn": waits["turn"], "text": "/clear" });
    (world.call(world.agent(), "agents.edit", edit).await).unwrap();
    world.ended(&slow).await;
    let view = world.ended(&waits).await;
    assert!(!view.turns.iter().any(|turn| turn.forgotten));
    let (_, view) = (world.finish(Some(&thread), "what do you remember")).await;
    assert!(last_reply(&view).contains("apples"), "{:?}", texts(&view));
}

/// What a Person set on a message goes with what was said.
#[tokio::test]
async fn a_reaction_to_what_was_cleared_is_not_told() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "the plan").await;
    let reply = (view.items.iter().rev())
        .find(|item| matches!(item.body, Body::Message { .. }))
        .unwrap();
    let react = json!({ "thread": thread, "item": reply.id, "emoji": "👍", "on": true });
    (world.call(world.person(), "agents.react", react).await).unwrap();
    world.finish(Some(&thread), "/clear").await;
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(read, "what did you read");
}

/// Cleared on another account before its Agent ran there: the divider says
/// the move too, once, and the new session is handed nothing.
#[cfg(unix)]
#[tokio::test]
async fn a_clear_after_a_move_says_the_move_and_hands_nothing_over() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(&thread), "/clear").await;
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(read, "what did you read");
    let said = texts(&world.thread(&thread).await);
    let moved: Vec<_> = said.iter().filter(|t| t.starts_with("moved: ")).collect();
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert!(
        moved[0].starts_with("moved: claude-a → other Handoff") && moved[0].contains("cleared"),
        "{moved:?}"
    );
}
