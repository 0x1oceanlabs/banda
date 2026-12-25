use super::*;

#[tokio::test]
async fn what_a_harness_does_by_itself_shows_in_a_turn_of_the_agents_own() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background").await;
    went_on(&world, &sent, "The task finished.").await;
    let view = world
        .until(&sent["task"], |v| v.turns[1].state == TurnState::Done)
        .await;
    assert_eq!(
        texts(&view),
        [
            "message: background",
            "message: Started a task.",
            "notice: Fake went on by itself.",
            "message: The task finished.",
        ]
    );
    let own = view.turns[1].id.to_string();
    assert_eq!(opened(root.path(), &json!(own)).0, "by_itself");
    assert_eq!(view.usage.map(|u| u.used), Some(60_000));
    let refused = world
        .on_turn("agents.retry", &json!(own))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

/// While a command the Agent started still runs in the background, the
/// turn it went on with by itself does not end, by what it cost or by its
/// silence: the Thread stays at work and calls no one, and no silence of
/// it reads as an Agent stuck. It ends once the command did (Roma,
/// 2026-12-03).
#[tokio::test]
async fn the_agents_own_turn_waits_while_a_command_of_its_runs_in_the_background() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(600));
    let world = World::new_with(root.path(), agents).await;
    let mut heard = world.doing().await;
    // What it says of the command comes 300 ms after the command ended,
    // less than a quiet: still in its turn (#3263).
    let sent = world.send(None, "background pending pause").await;
    let view = went_on(&world, &sent, "Still running. ").await;
    let own = json!(view.turns[1].id);
    // It said what that cost, and its quiet passed: it stepped never, as
    // far as a window hears, so its silence is not an Agent stuck.
    world
        .until(&sent["task"], |v| {
            v.usage.as_ref().map(|u| u.used) == Some(50_000)
        })
        .await;
    doing_of(&mut heard, &sent["task"], |one| {
        one.get("stepped").is_none()
    })
    .await;
    // Its quiets tick at 600 and 1200 ms: the command ends just before the
    // second, which falls in the gap before what it says of it.
    tokio::time::sleep(Duration::from_millis(1150)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(state(&view, &own), Some(TurnState::Running));

    std::fs::write(world.folder().await.join("ended"), "").unwrap();
    let view = world
        .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
        .await;
    assert_eq!(view.turns.len(), 2, "one turn of its own, not two");
    assert_eq!(
        texts(&view),
        [
            "message: background pending pause",
            "message: Started a task.",
            "notice: Fake went on by itself.",
            "message: Still running. The task finished.",
        ]
    );
}

/// A turn of the Agent's own that waits on a command ends as its Person
/// stops it, and by itself once the command said nothing for
/// `between::PATIENCE` quiets, as a server left running.
#[tokio::test]
async fn the_agents_own_turn_that_waits_ends_at_a_stop_and_after_a_long_silence() {
    let waiting = async |quiet: u64| {
        let root = tempfile::tempdir().unwrap();
        let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(quiet));
        let world = World::new_with(root.path(), agents).await;
        let sent = world.send(None, "background pending").await;
        let view = went_on(&world, &sent, "Still running. ").await;
        (root, world, sent.clone(), json!(view.turns[1].id))
    };
    let (_root, world, sent, own) = waiting(300).await;
    world.on_turn("agents.stop", &own).await.unwrap();
    world
        .until(&sent["task"], |v| {
            state(v, &own) == Some(TurnState::Stopped)
        })
        .await;

    let (_root, world, sent, own) = waiting(50).await;
    let view = world
        .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
        .await;
    assert_eq!(last_reply(&view), "message: Still running. ");
}

#[tokio::test]
async fn what_the_agent_does_at_once_after_a_turn_waits_for_that_turn_to_end() {
    for _ in 0..5 {
        let root = tempfile::tempdir().unwrap();
        let world = World::new(root.path()).await;
        let sent = world.send(None, "background at once").await;
        let view = world
            .until(&sent["task"], |v| {
                texts(v).iter().any(|t| t.contains("The task finished."))
                    && v.turns.iter().all(|t| t.state == TurnState::Done)
            })
            .await;
        // What it says right after its answer is never that turn's: it
        // goes on in a turn of its own, once that one ended.
        assert_eq!(view.turns.len(), 2, "{:?}", view.turns);
    }
}

/// What a Harness says after it answered a prompt comes after the turn has
/// ended, as Claude Code's workflows say what they do, with no time between
/// on the wire: it goes between turns, and a Question it asks there is
/// the Agent's own, not cancelled (#1182).
#[tokio::test]
async fn what_a_harness_says_at_once_after_it_answers_a_prompt_goes_between_turns() {
    for _ in 0..20 {
        let root = tempfile::tempdir().unwrap();
        let world = World::new(root.path()).await;
        let sent = world.send(None, "background at once asks").await;
        let thread = &sent["task"];
        let view = world.until(thread, |v| open(v).is_some()).await;
        let (question, _) = open(&view).unwrap();
        let answer = json!({ "item": question, "choice": "allow" });
        world
            .call(world.person(), "agents.answer", answer)
            .await
            .unwrap();
        let view = world
            .until(thread, |v| {
                v.turns.len() >= 2 && v.turns.iter().all(|t| t.state == TurnState::Done)
            })
            .await;
        assert_eq!(view.turns.len(), 2, "{:?}", view.turns);
        assert_eq!(
            texts(&view),
            [
                "message: background at once asks",
                "message: Started a task.",
                "notice: Fake went on by itself.",
                "message: The task finished.",
                "tool: Run a check (Done)",
                "question: Run a check (Answered)",
                "message: The check passed.",
            ]
        );
        let (first, own) = (&view.turns[0], &view.turns[1]);
        let check = view.items.iter().filter(|item| match &item.body {
            Body::Tool { title, .. } | Body::Question { title, .. } => title == "Run a check",
            _ => false,
        });
        let turns: Vec<_> = check.map(|item| item.turn).collect();
        assert_eq!(turns, [Some(own.id); 2], "the call and its Question");
        let items = &view.items;
        let begins = items.iter().position(|item| item.id == own.message);
        let last = items.iter().rposition(|item| item.turn == Some(first.id));
        assert!(
            last.unwrap() < begins.unwrap(),
            "the first turn holds nothing after its end: {:?}",
            texts(&view)
        );
    }
}

#[tokio::test]
async fn a_message_sent_while_the_agent_goes_on_by_itself_goes_at_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    assert_eq!(state(&view, &own), Some(TurnState::Running));
    let next = world.steer(&sent["task"], "and this").await;
    assert_ne!(next["turn"], own, "it gets a turn of its own");
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &own), Some(TurnState::Done));
    assert_eq!(last_reply(&view), "message: You said: and this");
}

#[tokio::test]
async fn a_person_stops_what_the_agent_does_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    world.on_turn("agents.stop", &own).await.unwrap();
    world
        .until(&sent["task"], |v| {
            state(v, &own) == Some(TurnState::Stopped)
        })
        .await;
}

#[tokio::test]
async fn what_the_agent_does_by_itself_stays_stopped_when_a_message_follows_the_stop() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    world.on_turn("agents.stop", &own).await.unwrap();
    let next = world.send(Some(&sent["task"]), "and this").await;
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &own), Some(TurnState::Stopped));
    assert_eq!(last_reply(&view), "message: You said: and this");
}

#[test]
fn a_restart_goes_on_once_with_what_the_agent_did_by_itself() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let sent = world.send(None, "background long").await;
            let view = went_on(world, &sent, "The task finished.").await;
            (sent, json!(view.turns[1].id))
        },
        async |world, (sent, own)| {
            let view = world
                .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
                .await;
            let line = "notice: A restart cut this turn short: Banda went on with it.";
            assert!(texts(&view).iter().any(|t| t == line), "{:?}", texts(&view));
            assert!(!view.held, "nothing a Person sent waits");
        },
    );
}

#[tokio::test]
async fn a_message_waits_while_the_agent_asks_in_a_turn_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background asks").await;
    let asking = "question: Run a check (Open)".to_owned();
    let view = world
        .until(&sent["task"], |v| texts(v).contains(&asking))
        .await;
    let own = json!(view.turns[1].id);
    let question = view.items.last().unwrap().id;
    let next = world.steer(&sent["task"], "and this").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(
        state(&view, &next["turn"]),
        Some(TurnState::Queued),
        "it waits for the answer"
    );
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &own), Some(TurnState::Done));
    assert_eq!(
        last_reply_in(&view, &next["turn"]),
        "message: You said: and this"
    );
    // The answer lets the message take the Agent's own turn over at once:
    // what it does with the answer comes as it comes, in a turn of its
    // own once that one ended (#2881).
    let passed = "message: The check passed.".to_owned();
    world
        .until(&sent["task"], |v| texts(v).contains(&passed))
        .await;
}

#[tokio::test]
async fn what_the_agent_does_by_itself_ends_when_it_goes_quiet_and_asks_nothing() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let sent = world.send(None, "background asks quiet").await;
    let asking = "question: Run a check (Open)".to_owned();
    let view = world
        .until(&sent["task"], |v| texts(v).contains(&asking))
        .await;
    let own = json!(view.turns[1].id);
    let question = view.items.last().unwrap().id;
    tokio::time::sleep(Duration::from_millis(900)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(
        state(&view, &own),
        Some(TurnState::Running),
        "a Question keeps it"
    );
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    let view = world
        .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
        .await;
    assert_eq!(last_reply(&view), "message: The check passed.");
}

#[tokio::test]
async fn a_harness_that_stops_while_the_agent_goes_on_by_itself_fails_that_turn_and_holds_the_queue()
 {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background dies").await;
    let view = world
        .until(&sent["task"], |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Failed
        })
        .await;
    assert_eq!(view.turns[1].failure, Some(Failure::HarnessStopped));
    // A message that waits does not start on a Harness that just died
    // without the Person seeing it (ADR 0018, decision 4).
    assert!(view.held);
}

#[tokio::test]
async fn a_command_that_ends_after_its_turn_opens_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background detached").await;
    let view = world
        .until(&sent["task"], |v| {
            v.usage.as_ref().map(|u| u.used) == Some(70_000)
        })
        .await;
    assert_eq!(view.turns.len(), 1);
    assert_eq!(
        texts(&view),
        [
            "message: background detached",
            "tool: Run the server (Done)"
        ]
    );
}
