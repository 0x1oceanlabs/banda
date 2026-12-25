use super::*;

fn position(view: &ThreadView, text: &str) -> usize {
    texts(view)
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("no {text:?} in {:?}", texts(view)))
}

#[tokio::test]
async fn a_message_sent_into_a_running_turn_joins_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let steered = world.steer(&wait["task"], "also this").await;
    assert_eq!(steered["turn"], wait["turn"], "no turn of its own");
    let view = world.ended(&wait).await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
    assert_eq!(view.turns.len(), 1);
    assert_eq!(
        texts(&view),
        [
            "message: wait here",
            "message: Waiting.",
            "message: also this",
            "message: Steered: also this.",
        ],
        "what the Agent says of it reads after it"
    );
    let item = view
        .items
        .iter()
        .find(|i| serde_json::to_value(i.id).unwrap() == steered["item"])
        .unwrap();
    assert_eq!(serde_json::to_value(item.turn).unwrap(), wait["turn"]);

    let alone = world.steer(&wait["task"], "and now").await;
    assert_ne!(
        alone["turn"], wait["turn"],
        "nothing runs: a turn of its own"
    );
    let view = world.ended(&alone).await;
    assert_eq!(last_reply(&view), "message: You said: and now");
}

#[tokio::test]
async fn a_harness_that_cannot_steer_stops_for_the_message() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_NO_STEERING", "1")]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    let wait = world.waiting(None).await;
    world.steer(&wait["task"], "instead this").await;
    let view = world
        .until(&wait["task"], |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Stopped));
    let requeued = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &requeued).0, "requeue");
    // Its fact said so as it waited, for a window to say why (#3470); it
    // has begun since, so its view says it no more.
    let queued = world.events_of(&wait["task"], "turn.queued").await;
    assert_eq!(queued.last().unwrap()["requeued"], json!(true));
    assert!(view.turns.iter().all(|turn| !turn.requeued));
    let said = "notice: Fake cannot take a message while it works, \
                so Banda stopped it to send yours.";
    assert!(position(&view, said) < position(&view, "message: instead this"));
    assert_eq!(last_reply(&view), "message: You said: instead this");
    assert!(!view.held, "a stop Banda made holds nothing");
}

#[tokio::test]
async fn a_waiting_message_changes_goes_and_waits_after_a_stop() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let second = world.send(Some(&thread), "second").await;
    let third = world.send(Some(&thread), "third").await;

    let edit = |turn: &Value, text: &str| {
        world.call(
            world.person(),
            "agents.edit",
            json!({ "turn": turn.clone(), "text": text }),
        )
    };
    edit(&second["turn"], "second, changed").await.unwrap();
    // One who is not its author is kept with it, once (#3407).
    let other = world.agent();
    for text in ["second, an Agent's", "second, changed"] {
        let changed = json!({ "turn": second["turn"].clone(), "text": text });
        world.call(other, "agents.edit", changed).await.unwrap();
    }
    world
        .on_turn("agents.withdraw", &third["turn"])
        .await
        .unwrap();
    let refused = edit(&wait["turn"], "no").await.unwrap_err();
    assert!(refused.message.contains("taken"), "{}", refused.message);
    let refused = edit(&second["turn"], "").await.unwrap_err();
    assert_eq!(
        refused.code,
        Code::Invalid,
        "a message needs text or an image"
    );
    let view = world.thread(&thread).await;
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Queued));
    assert_eq!(state(&view, &third["turn"]), Some(TurnState::Withdrawn));
    let editors = view.items.iter().find_map(|item| match &item.body {
        Body::Message {
            text, edited_by, ..
        } if text == "second, changed" => Some(edited_by.clone()),
        _ => None,
    });
    assert_eq!(editors, Some(vec![other]), "its author is no editor");

    world.on_turn("agents.stop", &wait["turn"]).await.unwrap();
    world
        .until(&thread, |v| {
            state(v, &wait["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&thread).await;
    assert!(view.held, "a stop holds the queue");
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Queued));

    world
        .call(world.person(), "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = world.ended(&second).await;
    assert!(!view.held);
    assert_eq!(last_reply(&view), "message: You said: second, changed");
    assert!(
        position(&view, "message: Waiting.") < position(&view, "message: second, changed"),
        "a message reads where its turn started: {:?}",
        texts(&view)
    );
}

#[tokio::test]
async fn a_waiting_message_sent_now_joins_the_running_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let later = world.send(Some(&wait["task"]), "now this").await;
    world.on_turn("agents.steer", &later["turn"]).await.unwrap();
    let view = world.ended(&wait).await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
    assert_eq!(state(&view, &later["turn"]), Some(TurnState::Withdrawn));
    assert_eq!(last_reply(&view), "message: Steered: now this.");
    assert_eq!(
        position(&view, "message: now this") + 1,
        position(&view, "message: Steered: now this.")
    );
    let refused = world
        .on_turn("agents.steer", &later["turn"])
        .await
        .unwrap_err();
    assert!(refused.message.contains("taken"), "{}", refused.message);
}

#[tokio::test]
async fn a_waiting_message_sent_now_without_steering_gets_a_turn_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_NO_STEERING", "1")]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    let wait = world.waiting(None).await;
    let later = world.send(Some(&wait["task"]), "now this").await;
    world.on_turn("agents.steer", &later["turn"]).await.unwrap();
    let view = world
        .until(&wait["task"], |v| {
            v.turns.len() == 3 && v.turns[2].state == TurnState::Done
        })
        .await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Stopped));
    assert_eq!(state(&view, &later["turn"]), Some(TurnState::Withdrawn));
    assert_eq!(last_reply(&view), "message: You said: now this");
}

#[tokio::test]
async fn a_message_sent_after_a_stop_waits_and_lets_the_queue_go_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let second = world.send(Some(&thread), "second").await;
    world.on_turn("agents.stop", &wait["turn"]).await.unwrap();
    let third = world.steer(&thread, "third").await;
    assert_ne!(
        third["turn"], wait["turn"],
        "a stopped turn takes no message"
    );
    assert_eq!(third["paused"], Value::Null, "a Person's lets it go on");
    let view = world.ended(&third).await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Stopped));
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
    assert_eq!(last_reply(&view), "message: You said: third");
    assert!(!view.held);
}

#[tokio::test]
async fn a_waiting_message_sent_now_after_a_stop_lets_the_queue_go_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let second = world.send(Some(&thread), "second").await;
    let third = world.send(Some(&thread), "third").await;
    world.on_turn("agents.stop", &wait["turn"]).await.unwrap();
    world.on_turn("agents.steer", &third["turn"]).await.unwrap();
    let view = world.ended(&third).await;
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
    assert_eq!(state(&view, &third["turn"]), Some(TurnState::Done));
    assert!(!view.held);
}

#[tokio::test]
async fn a_harness_that_stops_holds_the_queue_and_its_turn_goes_again_first() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let crash = world.send(Some(&thread), "crash").await;
    let after = world.send(Some(&thread), "after").await;
    let taken = world.send(Some(&thread), "taken back").await;
    world.steer(&thread, "go on").await;
    world.ended(&crash).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&thread).await;
    assert_eq!(state(&view, &crash["turn"]), Some(TurnState::Failed));
    assert_eq!(state(&view, &after["turn"]), Some(TurnState::Queued));
    assert!(view.held, "a Harness that stops holds the queue");
    // What waits there is not on its way: the failure calls its Person (#5322).
    let stands = json!(world.listed(&thread).await.stands);
    assert_eq!(stands["calls"], "failed");

    // A message taken back is no turn of the Thread's: the failed one is
    // still its latest, and goes again before the queue.
    world
        .on_turn("agents.withdraw", &taken["turn"])
        .await
        .unwrap();
    let again = world.on_turn("agents.retry", &crash["turn"]).await.unwrap();
    let twice = world.on_turn("agents.retry", &crash["turn"]).await;
    assert_eq!(
        twice.unwrap(),
        Value::Null,
        "a message goes again once at a time"
    );
    let view = world.ended(&again).await;
    assert_eq!(state(&view, &again["turn"]), Some(TurnState::Failed));
    assert_eq!(state(&view, &after["turn"]), Some(TurnState::Queued));

    world
        .call(world.person(), "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = world.ended(&after).await;
    assert_eq!(last_reply(&view), "message: You said: after");
}

/// A turn a restart cut goes on once, by a turn Banda opens with its
/// line in the Task, and the queue goes on behind it by itself: a cut no
/// longer holds it (ADR 0018, decision 4, amended 2026-12-10).
#[test]
fn a_restart_goes_on_once_with_the_turn_it_cut_and_the_queue_after_it() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let wait = world.waiting(None).await;
            let second = world.send(Some(&wait["task"]), "second").await;
            (wait, second)
        },
        async |world, (wait, second)| {
            let view = world.ended(&second).await;
            // The turn it cut went on, in itself, and ended before the
            // queue behind it started.
            assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
            assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
            assert_eq!(view.turns.len(), 2, "no turn was opened for it");
            assert!(view.turns[0].ended <= view.turns[1].started);
            assert!(!view.held, "a restart holds no queue");
            let line = "notice: A restart cut this turn short: Banda went on with it.";
            assert!(texts(&view).iter().any(|t| t == line), "{:?}", texts(&view));
        },
    );
}

/// #5257. A second cut after progress resumes the same turn ahead of
/// the held queue. Seed the prior recovery while the engine is down.
#[test]
fn a_restart_after_progress_resumes_before_the_queue() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let wait = world.send(None, "wait here").await;
            // Take the first checkpoint only after seeding the store.
            tokio::time::timeout(Duration::from_secs(60), async {
                loop {
                    let view = world
                        .kernel
                        .call(
                            world.person(),
                            "agents.task",
                            Some(world.project),
                            None,
                            json!({"thread": wait["task"]}),
                        )
                        .await
                        .unwrap();
                    let view: ThreadView = serde_json::from_value(view).unwrap();
                    if texts(&view).contains(&"message: Waiting.".to_owned()) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
            let second = world.send(Some(&wait["task"]), "second").await;
            (wait, second)
        },
        |_, project, (wait, _)| {
            let (sql, _) = store_in(root.path(), project);
            let turn = wait["turn"].as_str().unwrap();
            sql.execute(
                "UPDATE agents_threads SET held = 1 WHERE id = ?1",
                [wait["task"].as_str().unwrap()],
            )
            .unwrap();
            sql.execute(
                "UPDATE agents_turns SET restarted = 1,
                 started_at = started_at - 300000 WHERE id = ?1",
                [turn],
            )
            .unwrap();
            let tool = Body::Tool {
                title: "Read".into(),
                about: None,
                tool: ToolKind::Read,
                status: ToolStatus::Done,
                content: vec![],
                output: None,
                more: false,
            };
            for offset in [0, 300_000] {
                sql.execute(
                    "INSERT INTO agents_items (id, thread, turn, author, at, body)
                     SELECT ?1, t.thread, t.id, i.author, t.started_at + ?2, ?3
                     FROM agents_turns t JOIN agents_items i ON i.turn = t.id
                     WHERE t.id = ?4 AND json_extract(i.author, '$.kind') = 'agent' LIMIT 1",
                    rusqlite::params![
                        ItemId::new(),
                        offset,
                        serde_json::to_string(&tool).unwrap(),
                        turn
                    ],
                )
                .unwrap();
            }
        },
        async |world, (wait, second)| {
            let view = world.ended(&second).await;
            assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
            assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
            assert_eq!(view.turns.len(), 2);
            assert!(view.turns[0].ended <= view.turns[1].started);
            assert!(!view.held);
        },
    );
}

/// A turn a restart cut counts as at work while its Harness goes on with
/// it, as any turn does, so no update moves the engine onto a copy under
/// it. It holds what held in every try of #4441; the one move it saw while
/// such a turn ran is not reproduced.
#[test]
fn a_turn_a_restart_cut_counts_as_at_work_while_it_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let go = root.path().join("go");
    let go_at = go.display().to_string();
    // Only the engine after the restart counts here.
    let (working, restarted) = (Working::new(), std::cell::Cell::new(false));
    across_a_restart(
        root.path(),
        || {
            let env = [("FAKE_AGENT_GOES_ON_AT", go_at.as_str())];
            let agents = Agents::new(harnesses_with(&env));
            match restarted.replace(true) {
                true => agents.counted_in(working.clone()),
                false => agents,
            }
        },
        async |world| world.waiting(None).await,
        async |world, wait| {
            let line = "notice: A restart cut this turn short: Banda went on with it.";
            (world.until(&wait["task"], |v| texts(v).iter().any(|t| t == line))).await;
            // It goes on until `go` is there, counted the whole time.
            let count = working.count();
            let counted = |n: usize| {
                let mut count = count.clone();
                async move {
                    let counted = count.wait_for(|count| *count == n);
                    let counted = tokio::time::timeout(Duration::from_secs(10), counted);
                    counted.await.expect("the count comes").map(|_| ()).unwrap()
                }
            };
            counted(1).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(*count.borrow(), 1, "it is at work still");
            std::fs::write(&go, "").unwrap();
            let view = world.ended(&wait).await;
            assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
            counted(0).await;
        },
    );
}
