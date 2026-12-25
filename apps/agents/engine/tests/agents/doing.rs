use super::*;

#[tokio::test]
async fn the_file_a_turns_tool_calls_name_is_heard_as_each_starts_and_goes_as_the_turn_ends() {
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

    // It reads notes.md at its line 2, as ACP names the place.
    let sent = world.send(None, "walk the files").await;
    let piece = next_piece(&mut heard).await;
    let read = &piece["touched"][0];
    assert_eq!(read["thread"], sent["task"]);
    assert!(
        Path::new(read["path"].as_str().unwrap()).ends_with("notes.md"),
        "{read}"
    );
    assert_eq!((&read["line"], &read["kind"]), (&json!(2), &json!("read")));

    // Then it writes src/util.ts.
    world.steer(&sent["task"], "go on").await;
    let piece = next_piece(&mut heard).await;
    let wrote = &piece["touched"][0];
    assert!(
        Path::new(wrote["path"].as_str().unwrap()).ends_with("src/util.ts"),
        "{wrote}"
    );
    assert_eq!(wrote["kind"], json!("write"));
    assert!(wrote["at"].as_i64().unwrap() >= read["at"].as_i64().unwrap());

    // Its turn ends: it works on nothing.
    world.steer(&sent["task"], "done").await;
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
}

#[tokio::test]
async fn what_a_turn_does_is_heard_as_it_changes_listed_and_gone_as_the_turn_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = world.doing().await;
    let none = json!({ "all": true, "threads": [] });
    assert_eq!(next_piece(&mut heard).await, none);

    // It reads card.ts, named by its base name.
    let sent = world.send(None, "doing read src/card.ts").await;
    let thread = &sent["task"];
    let read = doing_of(&mut heard, thread, |one| one["doing"]["what"] == "read").await;
    assert_eq!(read["doing"]["title"], json!("card.ts"));

    // Then it runs the tests: what it does moves on, and so does when it
    // last said anything.
    world.steer(thread, "doing execute pnpm test").await;
    let runs = doing_of(&mut heard, thread, |one| one["doing"]["what"] == "execute").await;
    assert_eq!(runs["doing"]["title"], json!("pnpm test"));
    let (stepped, since) = (&runs["stepped"], &runs["doing"]["since"]);
    assert!(stepped.as_i64() > read["stepped"].as_i64(), "{runs}");
    assert!(since.as_i64() > read["doing"]["since"].as_i64(), "{runs}");

    // A window that comes now hears it at once, and the list shows it.
    let mut later = world.doing().await;
    let all = json!({ "all": true, "threads": [runs] });
    assert_eq!(next_piece(&mut later).await, all);
    let listed = serde_json::to_value(world.listed(thread).await).unwrap();
    assert_eq!(
        (&listed["doing"], &listed["stepped"]),
        (&runs["doing"], stepped)
    );

    // It replies, and its turn ends: the Thread does nothing.
    world.steer(thread, "that is all").await;
    let ended = doing_of(&mut heard, thread, |one| one.get("stepped").is_none()).await;
    assert_eq!(ended, json!({ "thread": thread }));
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert!(texts(&view).contains(&"message: Done: that is all.".to_owned()));
    let listed = serde_json::to_value(world.listed(thread).await).unwrap();
    assert!(listed.get("doing").is_none(), "{listed}");
    assert!(listed.get("stepped").is_none(), "{listed}");
}

#[tokio::test]
async fn a_turn_that_waits_on_its_usage_limit_says_until_when_and_does_not_fail() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = world.doing().await;
    next_piece(&mut heard).await;
    let before = banda_kernel::now_ms();
    let sent = world.send(None, "limit wait").await;
    let thread = &sent["task"];
    let waits = doing_of(&mut heard, thread, |one| one["limit_until"].is_i64()).await;
    let until = waits["limit_until"].as_i64().unwrap();
    let hour = 3_600_000;
    assert!(until >= before - 1000 + hour, "an hour on: {waits}");
    assert!(
        until <= banda_kernel::now_ms() + hour,
        "an hour on: {waits}"
    );

    // A message goes into it, and it goes on to the end of its turn.
    world.steer(thread, "go on").await;
    let ended = doing_of(&mut heard, thread, |one| one.get("stepped").is_none()).await;
    assert_eq!(ended, json!({ "thread": thread }));
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
}
