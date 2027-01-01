use super::*;

/// A side chat knows its Task and the Task hears none of it (ADR 0209):
/// nothing is copied into it, no list has it, and its Agent is told with
/// each message where it is.
#[tokio::test]
async fn a_side_chat_knows_its_task_and_the_task_hears_none_of_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, before) = world.finish(None, "remember apples").await;
    let side = world.side_chat(&task).await.unwrap();
    assert_ne!(side, task);
    let view = world.thread(&side).await;
    assert_eq!(view.thread.title, "Side chat");
    assert_eq!(view.side_of.map(|of| json!(of)), Some(task.clone()));
    assert_eq!(view.forked_from, None);
    assert!(view.turns.is_empty() && view.items.is_empty());
    // The fact its start is says so, for a window's own list.
    let started = world.events_of(&side, "thread.started").await;
    assert_eq!(started[0]["side_of"], task);

    let (_, view) = world.finish(Some(&side), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples.");
    let (_, view) = world.finish(Some(&side), "what did you read").await;
    let read = last_reply(&view);
    assert!(read.contains("This is a side chat of your Task"), "{read}");
    let wrote = "message: what did you read".to_owned();
    assert!(texts(&view).contains(&wrote), "as its Person wrote it");

    assert_eq!(world.all_listed().await, [json!(task)]);
    let after = world.thread(&task).await;
    assert_eq!(texts(&after), texts(&before));
    assert_eq!(after.side_of, None);
}

/// The Question the Person chose is not necessarily in the fork, and
/// another card may be open in the same Task or in another window.
#[tokio::test]
async fn a_side_chat_reads_only_the_question_its_message_discusses() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, first) = world.finish(None, "remember layouts").await;
    let side = world.side_chat(&task).await.unwrap();
    let when = world.asks(&task, "When do we ship?").await;
    let which = world.asks(&task, "Which layout stays?").await;
    let send = |to: &Value, id: ItemId| {
        let ask = json!({ "task": to, "text": "what did you read", "discusses": id });
        world.call(world.person(), "agents.send", ask)
    };

    for (id, yes, no) in [
        (which, "Which layout", "When do we"),
        (when, "When do we", "Which layout"),
    ] {
        let sent = send(&side, id).await.unwrap();
        let view = world
            .until(&side, |v| state(v, &sent["turn"]) == Some(TurnState::Done))
            .await;
        let read = last_reply(&view);
        assert!(read.contains(yes) && !read.contains(no), "{read}");
        for line in ["Both are built.", "Two plans", "Three columns"] {
            assert!(read.contains(line), "{read}");
        }
        assert!(texts(&view).contains(&"message: what did you read".to_owned()));
        assert!(open(&view).is_none());
    }

    let (other, _) = world.finish(None, "hello").await;
    let theirs = world.asks(&other, "Not ours").await;
    for (thread, entry) in [
        (&side, theirs),
        (&task, when),
        (&side, first.items[0].id),
        (&side, ItemId::new()),
    ] {
        assert_eq!(send(thread, entry).await.unwrap_err().code, Code::Invalid);
    }
    assert_eq!(world.thread(&side).await.turns.len(), 2);
    assert_eq!(world.thread(&task).await.turns.len(), 1);
    assert_eq!(world.listed(&task).await.asking.len(), 2);
}

/// The Harness hears the instruction. History, events and search keep
/// the action the Person took. No request submits the waiting Question.
#[tokio::test]
async fn a_side_chat_keeps_draft_requests_apart_from_the_instruction() {
    let root = tempfile::tempdir().unwrap();
    let recordings = root.path().join("recordings");
    let fake = Harnesses::new(vec![recorded_fake(&recordings)]);
    let world = World::new_with(root.path(), Agents::new(fake)).await;
    let (task, _) = world.finish(None, "remember layouts").await;
    let side = world.side_chat(&task).await.unwrap();
    world.send(Some(&task), "choose with drinks").await;
    let id = open(&world.until(&task, asking).await).unwrap().0;
    let answer = |field| {
        json!({
            "task": side, "discusses": id, "draft": {"kind": "answer", "field": field}
        })
    };
    let message = json!({"task": side, "draft": {"kind": "message"}});
    for (request, label) in [
        (message, "You asked for a draft message"),
        (answer(1), "You asked for a draft answer"),
        (answer(2), "You asked for a draft answer"),
    ] {
        let sent = world
            .call(world.person(), "agents.send", request.clone())
            .await
            .unwrap();
        let view = world
            .until(&side, |v| state(v, &sent["turn"]) == Some(TurnState::Done))
            .await;
        assert_eq!(
            last_reply_in(&view, &sent["turn"]),
            "message: Keep both layouts until the migration is complete."
        );
        let events = world.events_of(&side, "message.posted").await;
        let posted = events.last().unwrap();
        let item = view
            .items
            .iter()
            .find(|i| json!(i.id) == posted["item"])
            .unwrap();
        for message in [posted, &json!(item.body)] {
            assert_eq!(message["text"], label);
            assert_eq!(message["draft"], request["draft"]);
        }
    }

    let requests = sent_lines(&recordings);
    let prompts: Vec<_> = requests
        .iter()
        .filter(|f| f["method"] == "session/prompt")
        .filter_map(|f| f["params"]["prompt"][0]["text"].as_str())
        .filter(|text| text.contains("From our discussion, draft "))
        .collect();
    assert_eq!(prompts.len(), 3, "{prompts:?}");
    for target in [
        "my next message to the main Task",
        r#"field 1 ("Colour")"#,
        r#"field 2 ("Drinks")"#,
    ] {
        let prompt = prompts.iter().find(|text| text.contains(target)).unwrap();
        assert!(prompt.ends_with("Do not use tools, act, or send anything."));
        assert!(!prompt.contains("You asked for a draft"));
    }
    let search = |words| world.call(world.person(), "agents.search", json!({ "words": words }));
    assert_eq!(search("discussion draft").await.unwrap(), json!([]));
    let found = search("draft answer").await.unwrap();
    assert_eq!(found[0]["snippet"], "You asked for a draft answer");
    assert_eq!(open(&world.thread(&task).await).unwrap().0, id);
    world.answer(id, "decline").await;
    world.until(&task, settled(2)).await;
    assert_eq!(
        world
            .call(world.person(), "agents.send", answer(2))
            .await
            .unwrap_err()
            .code,
        Code::Invalid
    );
}

#[tokio::test]
async fn a_side_chat_only_drafts_for_its_person_and_the_chosen_field_of_its_task() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "remember layouts").await;
    let side = world.side_chat(&task).await.unwrap();
    let question = world.asks(&task, "Which layout?").await;
    let (other, _) = world.finish(None, "hello").await;
    let theirs = world.asks(&other, "When?").await;
    let answer = json!({ "kind": "answer", "field": 1 });
    let message = json!({ "kind": "message" });
    let ask = |who, request| world.call(who, "agents.send", request);
    for args in [
        json!({ "task": task, "draft": message }),
        json!({ "task": side, "draft": message, "text": "Also do this" }),
        json!({ "task": side, "draft": message, "steer": true }),
        json!({ "task": side, "draft": message, "discusses": question }),
        json!({ "task": side, "draft": answer }),
        json!({ "task": side, "draft": answer, "discusses": theirs }),
        json!({ "task": side, "draft": {"kind": "answer", "field": 0}, "discusses": question }),
        json!({ "task": side, "draft": {"kind": "answer", "field": 2}, "discusses": question }),
    ] {
        assert_eq!(
            ask(world.person(), args).await.unwrap_err().code,
            Code::Invalid
        );
    }
    let args = json!({ "task": side, "draft": message });
    assert_eq!(
        ask(world.agent(), args).await.unwrap_err().code,
        Code::Invalid
    );
    assert!(world.thread(&side).await.turns.is_empty());
    assert_eq!(world.thread(&task).await.turns.len(), 1);
}

#[tokio::test]
async fn a_side_chat_refuses_a_stale_question_but_keeps_words_already_queued() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, first) = world.finish(None, "remember layouts").await;
    let side = world.side_chat(&task).await.unwrap();
    let id = world.asks(&task, "Which layout stays?").await;
    let params = json!({ "task": side, "text": "what did you read", "discusses": id });
    world.send(Some(&side), "please ask first").await;
    let permission = open(&world.until(&side, asking).await).unwrap().0;
    let send = || world.call(world.person(), "agents.send", params.clone());
    let queued = send().await.unwrap();
    assert_eq!(
        state(&world.thread(&side).await, &queued["turn"]),
        Some(TurnState::Queued)
    );
    world
        .call(agent_of(&first), "agents.unask", json!({ "question": id }))
        .await
        .unwrap();
    // A new send must not silently lose its selection or enter the queue.
    assert_eq!(send().await.unwrap_err().code, Code::Invalid);
    assert_eq!(world.thread(&side).await.turns.len(), 2);
    // At delivery a plain /side would see this one waiting Harness card.
    // The queued message had a different selection and must see neither.
    world.send(Some(&task), "choose").await;
    let other = open(&world.until(&task, asking).await).unwrap().0;
    world.answer(permission, "reject").await;
    let done = world.until(&side, settled(2)).await;
    assert!(!last_reply(&done).contains("Which layout"));
    assert!(!last_reply(&done).contains("Which colour"));
    assert!(last_reply(&done).ends_with("what did you read"));
    world.answer(other, "decline").await;
    world.until(&task, settled(2)).await;

    world
        .on_turn("agents.rewind", &json!(first.turns[0].id))
        .await
        .unwrap();
    assert_eq!(send().await.unwrap_err().code, Code::Invalid);
    assert_eq!(world.thread(&side).await.turns.len(), 2);
    let (_, done) = world.finish(Some(&side), "what did you read").await;
    assert!(last_reply(&done).ends_with("what did you read"));
    assert!(!last_reply(&done).contains("Which layout"));
}

/// The Task hears of the files, never of the discussion. It opens no
/// turn and its Agent sees the notice once, on the next prompt.
#[tokio::test]
async fn the_task_hears_once_when_a_side_chat_changes_files() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, first) = world.finish(None, "remember apples").await;
    let side = world.side_chat(&task).await.unwrap();
    world.finish(Some(&side), "what do you remember").await;
    assert_eq!(notices(&world.thread(&task).await), notices(&first));

    let waiting = world.send(Some(&task), "please ask first").await;
    let before = world.until(&task, asking).await;
    let item = open(&before).unwrap().0;
    world
        .finish(Some(&side), "please edit the notes in private")
        .await;
    let after = world.thread(&task).await;
    let line = r#"Side chat changed "/work/notes.md"."#;
    assert_eq!(notices(&after), [line]);
    assert_eq!(after.turns.len(), before.turns.len());
    assert_eq!(state(&after, &waiting["turn"]), Some(TurnState::Running));
    assert_eq!(open(&after).unwrap().0, item);
    world.answer(item, "reject").await;
    world.until(&task, settled(2)).await;
    let (_, read) = world.finish(Some(&task), "what did you read").await;
    let prompt = last_reply(&read);
    assert_eq!(prompt.matches(line).count(), 1, "{prompt}");
    assert!(!prompt.contains("in private"), "{prompt}");
    let (_, again) = world.finish(Some(&task), "what did you read").await;
    assert!(!last_reply(&again).contains(line));
    let (_, ordinary) = world.finish(Some(&task), "edit the notes").await;
    assert_eq!(
        notices(&ordinary),
        [line],
        "only the side chat reports back"
    );
}

/// The latest side chat is the one opened, while its Task went no
/// further; then a new one is made, which knows what came since.
#[tokio::test]
async fn a_side_chat_is_opened_again_until_its_task_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "remember apples").await;
    let first = world.side_chat(&task).await.unwrap();
    assert_eq!(world.side_chat(&task).await.unwrap(), first);
    let refused = world.side_chat(&first).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "none of a side chat");

    world.finish(Some(&task), "remember pears").await;
    let second = world.side_chat(&task).await.unwrap();
    assert_ne!(second, first);
    let (_, view) = world.finish(Some(&second), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples, pears.");
    let (_, view) = world.finish(Some(&first), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples.");
}

#[tokio::test]
async fn a_side_chat_of_a_new_fork_knows_its_copied_turn_before_and_during_its_first_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, first) = world.finish(None, "remember apples").await;
    world.finish(Some(&task), "remember pears").await;
    for running in [false, true] {
        let fork = world
            .on_turn("agents.fork", &json!(first.turns[0].id))
            .await
            .unwrap();
        let thread = &fork["thread"];
        if running {
            world.send(Some(thread), "please ask first").await;
            world.until(thread, asking).await;
        } else {
            // Copies made before #4995 lack the Harness on their turns.
            let (sql, _) = store_in(root.path(), world.project);
            sql.execute(
                "UPDATE agents_turns SET harness = NULL WHERE thread = ?1",
                [thread.as_str().unwrap()],
            )
            .unwrap();
        }
        let side = world.side_chat(thread).await.unwrap();
        let (_, reply) = world.finish(Some(&side), "what do you remember").await;
        assert_eq!(last_reply(&reply), "message: I remember: apples.");
        let view = world.thread(thread).await;
        if running {
            world.answer(open(&view).unwrap().0, "reject").await;
            world.until(thread, settled(2)).await;
        } else {
            assert_eq!(view.turns.len(), 1);
        }
    }
}

#[tokio::test]
async fn a_side_chat_after_a_clear_starts_fresh_at_the_next_live_question() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "remember apples").await;
    let old = world.side_chat(&task).await.unwrap();
    world.finish(Some(&task), "/clear").await;
    world.send(Some(&task), "please ask first").await;
    let waiting = world.until(&task, asking).await;
    let item = open(&waiting).unwrap().0;
    let side = world.side_chat(&task).await.unwrap();
    assert_ne!(side, old);
    let (_, read) = ask_read(&world, &side).await;
    assert!(read.contains("Run a check"), "{read}");
    assert!(!read.contains("apples"), "{read}");
    let (_, view) = world.finish(Some(&side), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: .");
    assert_eq!(open(&world.thread(&task).await).unwrap().0, item);
    world.answer(item, "reject").await;
    world.until(&task, settled(3)).await;
}

#[tokio::test]
async fn a_side_chat_knows_the_last_ended_turn_while_the_next_runs_and_one_waits() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, first) = world.finish(None, "remember apples").await;
    let running = world.waiting(Some(&task)).await;
    let queued = world.send(Some(&task), "remember pears").await;
    let fork = json!({ "turn": first.turns[0].id });
    let refused = world.call(world.person(), "agents.fork", fork).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);

    let side = world.side_chat(&task).await.unwrap();
    let (_, view) = world.finish(Some(&side), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples.");
    assert_eq!(world.side_chat(&task).await.unwrap(), side);
    let view = world.thread(&task).await;
    assert_eq!(state(&view, &running["turn"]), Some(TurnState::Running));
    assert_eq!(state(&view, &queued["turn"]), Some(TurnState::Queued));
    world
        .on_turn("agents.withdraw", &queued["turn"])
        .await
        .unwrap();
    world
        .on_turn("agents.stop", &running["turn"])
        .await
        .unwrap();
}

#[tokio::test]
async fn a_side_chat_reads_the_waiting_permission_without_answering_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "remember apples").await;
    let side = world.side_chat(&task).await.unwrap();
    let sent = world.send(Some(&task), "please ask first").await;
    let before = world.until(&task, asking).await;
    let item = open(&before).unwrap().0;
    assert_eq!(world.side_chat(&task).await.unwrap(), side);
    let (_, read) = ask_read(&world, &side).await;
    assert!(
        read.contains("Run a check") && read.contains("Reject"),
        "{read}"
    );
    let after = world.thread(&task).await;
    assert_eq!(open(&after).unwrap().0, item);
    assert_eq!(state(&after, &sent["turn"]), Some(TurnState::Running));
    assert_eq!(texts(&after), texts(&before));

    world.answer(item, "reject").await;
    world.until(&task, settled(2)).await;
    world.send(Some(&task), "choose").await;
    let next = world.until(&task, asking).await;
    let (_, read) = ask_read(&world, &side).await;
    assert!(!read.contains("Run a check"), "{read}");
    assert!(!read.contains("Which colour?"), "an older tab: {read}");
    world.answer(open(&next).unwrap().0, "decline").await;
}

#[tokio::test]
async fn a_side_chat_does_not_choose_between_two_harness_questions() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let task = &sent["task"];
    let (permission, _) = asked(&world.until(task, asking).await).unwrap();
    world.send(Some(task), "choose").await;
    world.until(task, |v| questions(v).len() == 2).await;
    assert_eq!(world.listed(task).await.asking.len(), 2);

    let side = world.side_chat(task).await.unwrap();
    let (_, read) = ask_read(&world, &side).await;
    assert!(!read.contains("pnpm vitest"), "{read}");
    assert!(!read.contains("Which colour?"), "{read}");
    assert_eq!(world.listed(task).await.asking.len(), 2);

    world.answer(permission, "allow-once").await;
    let (_, read) = ask_read(&world, &side).await;
    assert!(read.contains("Which colour?"), "{read}");
    let question = open(&world.thread(task).await).unwrap().0;
    world.answer(question, "decline").await;
}

#[tokio::test]
async fn a_side_chat_never_quotes_a_waiting_question_for_another_agent() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (other, asking_agent) = world.finish(None, "hello").await;
    let first = world.send(None, "please ask first").await;
    let task = &first["task"];
    let item = open(&world.until(task, asking).await).unwrap().0;
    let side = world.side_chat(task).await.unwrap();
    world
        .write(agent_of(&asking_agent), Some(&side), "what did you read")
        .await
        .unwrap();
    let read = last_reply(&world.until(&side, settled(1)).await);
    assert!(read.contains("what did you read"), "{read}");
    assert!(!read.contains("Run a check"), "{read}");
    let answer = world.until(&other, settled(2)).await;
    assert!(
        texts(&answer)
            .iter()
            .all(|text| !text.contains("Run a check"))
    );
    assert_eq!(open(&world.thread(task).await).unwrap().0, item);
    world.answer(item, "reject").await;
}

#[tokio::test]
async fn a_side_chat_never_quotes_a_card_for_words_an_agent_rewrote_in_the_queue() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let first = world.send(None, "choose").await;
    let task = &first["task"];
    let item = open(&world.until(task, asking).await).unwrap().0;
    let side = world.side_chat(task).await.unwrap();
    world.send(Some(&side), "please ask first").await;
    let waits = open(&world.until(&side, asking).await).unwrap().0;
    for words in [
        json!({ "task": side, "text": "explain" }),
        json!({ "task": side, "text": "explain", "discusses": item }),
        json!({ "task": side, "draft": { "kind": "answer", "field": 1 }, "discusses": item }),
    ] {
        let queued = world
            .call(world.person(), "agents.send", words)
            .await
            .unwrap();
        let edit = json!({ "turn": queued["turn"], "text": "what did you read" });
        world
            .call(world.agent(), "agents.edit", edit)
            .await
            .unwrap();
    }
    world.answer(waits, "reject").await;
    let done = world.until(&side, settled(4)).await;
    assert!(
        !done
            .items
            .iter()
            .any(|item| matches!(item.body, Body::Message { draft: Some(_), .. }))
    );
    for turn in &done.turns[1..] {
        let read = last_reply_in(&done, &json!(turn.id));
        assert!(read.contains("what did you read"), "{read}");
        assert!(!read.contains("Which colour?"), "{read}");
    }
    world.answer(item, "decline").await;
}

#[tokio::test]
async fn a_side_chat_rewinds_its_own_entries_before_the_tasks_first_reply() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "choose").await;
    let task = &sent["task"];
    let item = open(&world.until(task, asking).await).unwrap().0;
    let side = world.side_chat(task).await.unwrap();
    world.finish(Some(&side), "keep the first").await;
    let (_, second) = world.finish(Some(&side), "forget the second").await;
    world
        .on_turn("agents.rewind", &json!(second.turns[1].id))
        .await
        .unwrap();
    let (_, read) = ask_read(&world, &side).await;
    assert!(
        read.contains("[Side chat] [Person] keep the first"),
        "{read}"
    );
    assert!(!read.contains("forget the second"), "{read}");
    assert_eq!(open(&world.thread(task).await).unwrap().0, item);
    world.answer(item, "decline").await;
    world.until(task, settled(1)).await;
}

#[tokio::test]
async fn a_side_chat_during_the_first_turn_stays_with_it_after_rewind() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let first = world.send(None, "choose").await;
    let task = &first["task"];
    let item = open(&world.until(task, asking).await).unwrap().0;
    let old = world.side_chat(task).await.unwrap();
    assert!(ask_read(&world, &old).await.1.contains("Which colour?"));
    world.answer(item, "decline").await;
    world.until(task, settled(1)).await;
    world
        .on_turn("agents.rewind", &first["turn"])
        .await
        .unwrap();

    world.send(Some(task), "please ask first").await;
    let item = open(&world.until(task, asking).await).unwrap().0;
    let (_, read) = ask_read(&world, &old).await;
    assert!(!read.contains("Run a check"), "{read}");
    let fresh = world.side_chat(task).await.unwrap();
    assert_ne!(fresh, old);
    assert_eq!(world.side_chat(task).await.unwrap(), fresh);
    assert!(ask_read(&world, &fresh).await.1.contains("Run a check"));
    world.answer(item, "reject").await;
}

#[tokio::test]
async fn a_side_chat_never_forks_a_live_session_at_another_harnesses_reply() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = world.finish(None, "remember apples").await;
    let switch = json!({ "thread": task, "harness": "other" });
    world
        .call(world.person(), "agents.switch", switch)
        .await
        .unwrap();
    world.send(Some(&task), "please ask first").await;
    let before = world.until(&task, asking).await;
    let item = open(&before).unwrap().0;
    let side = world.side_chat(&task).await.unwrap();
    let (_, read) = ask_read(&world, &side).await;
    assert!(read.contains("Run a check"), "{read}");
    assert!(read.contains("remember apples"), "{read}");
    assert_eq!(open(&world.thread(&task).await).unwrap().0, item);
    world.answer(item, "reject").await;
    world.until(&task, settled(2)).await;
}

#[tokio::test]
async fn a_side_chat_can_discuss_a_harness_question_in_the_first_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "choose").await;
    let task = &sent["task"];
    let before = world.until(task, asking).await;
    let item = open(&before).unwrap().0;
    let side = world.side_chat(task).await.unwrap();
    assert_eq!(world.side_chat(task).await.unwrap(), side);
    let ask = json!({ "task": side, "text": "what did you read", "discusses": item });
    let sent = world
        .call(world.person(), "agents.send", ask)
        .await
        .unwrap();
    let view = world
        .until(&side, |v| state(v, &sent["turn"]) == Some(TurnState::Done))
        .await;
    let read = last_reply(&view);
    for words in ["Which colour?", "Red", "Blue", "Like the sea"] {
        assert!(read.contains(words), "{read}");
    }
    assert!(open(&view).is_none());
    assert_eq!(open(&world.thread(task).await).unwrap().0, item);
    world.answer(item, "decline").await;
    world.until(task, settled(1)).await;
    let stale = json!({ "task": side, "text": "again", "discusses": item });
    let refused = world.call(world.person(), "agents.send", stale).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);
    assert_eq!(world.thread(&side).await.turns.len(), 1);
    world.finish(Some(task), "remember pears").await;
    assert_ne!(world.side_chat(task).await.unwrap(), side);
}

#[tokio::test]
async fn a_side_chat_retells_neither_conversation_past_its_clear() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "remember oldest").await;
    world.finish(Some(&task), "/clear").await;
    // An unnamed reply requires a retelling of the Task.
    world.finish(Some(&task), "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    let (_, first) = ask_read(&world, &side).await;
    assert!(first.contains("[Person] hello"), "{first}");
    assert!(!first.contains("oldest"), "{first}");

    world.finish(Some(&side), "remember private").await;
    world.finish(Some(&side), "/clear").await;
    let (_, fresh) = ask_read(&world, &side).await;
    assert!(!fresh.contains("<history>"), "{fresh}");
    assert!(
        !fresh.contains("private") && !fresh.contains("hello"),
        "{fresh}"
    );
    // Rewinding the side chat rebuilds its history. Still cleared.
    world.finish(Some(&side), "survives").await;
    let (_, view) = world.finish(Some(&side), "discarded").await;
    let last = json!(view.turns.last().unwrap().id);
    world.on_turn("agents.rewind", &last).await.unwrap();
    let (_, read) = ask_read(&world, &side).await;
    assert!(read.contains("[Person] survives"), "{read}");
    for forgotten in ["oldest", "hello", "private", "discarded"] {
        assert!(!read.contains(forgotten), "{read}");
    }
}

/// Even the rewind to before the first turn removes no /clear boundary
/// from the conversation a side chat can read, only from its display.
#[tokio::test]
async fn a_side_chat_rewound_to_the_start_never_recovers_its_cleared_task() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    for (message, first) in [("hello", "/clear"), ("remember plums", "hello")] {
        let (task, _) = world.finish(None, message).await;
        let side = world.side_chat(&task).await.unwrap();
        let (_, view) = world.finish(Some(&side), first).await;
        if first != "/clear" {
            world.finish(Some(&side), "/clear").await;
        }
        let turn = json!(view.turns[0].id);
        world.on_turn("agents.rewind", &turn).await.unwrap();
        let (_, read) = ask_read(&world, &side).await;
        assert!(!read.contains("<history>"), "{read}");
        assert!(!read.contains(message), "{read}");
    }
}

/// A handoff or a return to a parked session only tells the next
/// Harness what actually ran, in both conversations.
#[tokio::test]
async fn a_side_chat_and_its_task_never_handoff_a_withdrawn_message() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = world.finish(None, "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    for thread in [&side, &task] {
        for harness in ["other", "fake"] {
            world.finish(Some(thread), "remember cherries").await;
            let running = world.send(Some(thread), "wait here").await;
            world
                .until(thread, |v| {
                    state(v, &running["turn"]) == Some(TurnState::Running)
                })
                .await;
            let taken = world.send(Some(thread), "withdrawn mango").await;
            world
                .on_turn("agents.withdraw", &taken["turn"])
                .await
                .unwrap();
            world
                .on_turn("agents.stop", &running["turn"])
                .await
                .unwrap();
            world.ended(&running).await;
            let switch = json!({ "thread": thread, "harness": harness });
            world
                .call(world.person(), "agents.switch", switch)
                .await
                .unwrap();
            let (_, read) = ask_read(&world, thread).await;
            assert!(read.contains("[Person] remember cherries"), "{read}");
            assert!(!read.contains("mango"), "{read}");
        }
    }
}

/// A retry is the same message in a new turn. It must not be quoted
/// as part of the old session as well as being the new request.
#[tokio::test]
async fn a_side_chat_retry_on_another_harness_says_its_request_once() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = world.finish(None, "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    world.finish(Some(&side), "remember cherries").await;
    let words = "flaky what did you read";
    let failed = world.send(Some(&side), words).await;
    let view = world.ended(&failed).await;
    assert_eq!(state(&view, &failed["turn"]), Some(TurnState::Failed));
    let go = json!({ "turn": failed["turn"], "harness": "other" });
    let other = world
        .call(world.person(), "agents.go_on", go)
        .await
        .unwrap();
    // Fake fails once in each process.
    let view = world.ended(&other).await;
    assert_eq!(state(&view, &other["turn"]), Some(TurnState::Failed));
    let retry = world.on_turn("agents.retry", &other["turn"]).await.unwrap();
    let view = world.ended(&retry).await;
    let read = last_reply(&view);
    assert!(read.contains("[Person] remember cherries"), "{read}");
    assert_eq!(read.matches(words).count(), 1, "{read}");
}

#[tokio::test]
async fn a_side_chat_takes_only_its_history_when_the_reply_has_no_name() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, first) = world.finish(None, "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    assert!(world.thread(&side).await.items.is_empty());
    assert_eq!(world.side_chat(&task).await.unwrap(), side);
    // The tab opened before this message, but its first question comes later.
    world.finish(Some(&task), "remember pears").await;
    let (_, view) = world.finish(Some(&side), "what did you read").await;
    let read = last_reply(&view);
    for line in [
        "[Person] hello",
        "[Agent] You said: hello",
        "This is a side chat",
    ] {
        assert!(read.contains(line), "{read}");
    }
    assert!(!read.contains("pears"), "{read}");
    assert!(!read.contains("moves to you"), "{read}");
    assert_eq!(view.turns.len(), 1);
    let (_, again) = world.finish(Some(&side), "what did you read").await;
    assert!(!last_reply(&again).contains("<history>"));
    assert_eq!(world.all_listed().await, [json!(task)]);
    let fork = json!({ "turn": first.turns[0].id });
    let refused = world.call(world.person(), "agents.fork", fork).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
}

#[tokio::test]
async fn a_side_chat_without_fork_support_retries_the_history_in_its_own_session() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_NO_FORK", "1")]));
    let world = World::new_with(root.path(), agents).await;
    let (task, first) = world.finish(None, "remember apples").await;
    let side = world.side_chat(&task).await.unwrap();
    let sent = world.send(Some(&side), "flaky what did you read").await;
    let failed = world.ended(&sent).await;
    assert_eq!(state(&failed, &sent["turn"]), Some(TurnState::Failed));
    let retry = world.on_turn("agents.retry", &sent["turn"]).await.unwrap();
    let view = world
        .until(&side, |v| state(v, &retry["turn"]) == Some(TurnState::Done))
        .await;
    let read = last_reply(&view);
    assert!(read.contains("[Person] remember apples"), "{read}");
    assert!(read.contains("[Agent] I will remember apples."), "{read}");
    assert!(!texts(&view).iter().any(|text| text.starts_with("moved:")));
    let (_, again) = world.finish(Some(&side), "what did you read").await;
    assert!(!last_reply(&again).contains("<history>"));
    // The new session does not share the Task's memory in either direction.
    world.finish(Some(&side), "remember pears").await;
    let (_, own) = world.finish(Some(&side), "what do you remember").await;
    assert_eq!(last_reply(&own), "message: I remember: pears.");
    assert_eq!(texts(&world.thread(&task).await), texts(&first));
    let (_, still) = world.finish(Some(&task), "what do you remember").await;
    assert_eq!(last_reply(&still), "message: I remember: apples.");
}

#[tokio::test]
async fn a_side_chat_freezes_a_retelling_before_new_questions_or_a_parent_rewind() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_NO_FORK", "1")]));
    let world = World::new_with(root.path(), agents).await;
    for rewind in [false, true] {
        let (task, first) = world.finish(None, "remember apricots").await;
        let side = world.side_chat(&task).await.unwrap();
        if rewind {
            world
                .on_turn("agents.rewind", &json!(first.turns[0].id))
                .await
                .unwrap();
            world.finish(Some(&task), "remember cherries").await;
        } else {
            world.asks(&task, "Later question").await;
        }
        let (_, view) = world.finish(Some(&side), "what did you read").await;
        let read = last_reply(&view);
        assert!(read.contains("[Person] remember apricots"), "{read}");
        assert!(
            !read.contains("cherries") && !read.contains("Later question"),
            "{read}"
        );
    }
}

#[tokio::test]
async fn a_side_chat_rewinds_into_a_fresh_session_with_only_the_retained_history() {
    for forks in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let harnesses = if forks {
            harnesses()
        } else {
            harnesses_with(&[("FAKE_AGENT_NO_FORK", "1")])
        };
        let world = World::new_with(root.path(), Agents::new(harnesses)).await;
        // An unnamed source reply needs a retelling even on a Harness
        // that can fork a session at a named one.
        let (task, _) = world.finish(None, "hello").await;
        let side = world.side_chat(&task).await.unwrap();
        let (_, first) = world.finish(Some(&side), "remember pears").await;
        if !forks {
            let (_, second) = world.finish(Some(&side), "remember plums").await;
            world
                .on_turn("agents.rewind", &json!(second.turns[1].id))
                .await
                .unwrap();
            let (_, view) = world.finish(Some(&side), "what did you read").await;
            let read = last_reply(&view);
            assert!(
                read.contains("[Side chat] [Person] remember pears"),
                "{read}"
            );
            assert!(
                read.contains("[Person] hello") && !read.contains("plums"),
                "{read}"
            );
        }
        world
            .on_turn("agents.rewind", &json!(first.turns[0].id))
            .await
            .unwrap();
        let (_, view) = world.finish(Some(&side), "what did you read").await;
        let read = last_reply(&view);
        assert!(
            read.contains("[Person] hello") && !read.contains("pears"),
            "{read}"
        );
        let (_, forgot) = world.finish(Some(&side), "what do you remember").await;
        assert_eq!(last_reply(&forgot), "message: I remember: .");
    }
}

#[tokio::test]
async fn a_side_chat_can_rewind_after_an_unnamed_reply() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    world.finish(Some(&side), "keep the first").await;
    let (_, second) = world.finish(Some(&side), "forget the second").await;
    let turn = json!(second.turns[1].id);
    world.on_turn("agents.may_rewind", &turn).await.unwrap();
    world.on_turn("agents.rewind", &turn).await.unwrap();
    let (_, view) = world.finish(Some(&side), "what did you read").await;
    let read = last_reply(&view);
    assert!(
        read.contains("[Side chat] [Person] keep the first"),
        "{read}"
    );
    assert!(!read.contains("forget the second"), "{read}");
}

#[tokio::test]
async fn a_side_chat_takes_the_original_history_after_both_chats_rewind() {
    for forks in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let harnesses = if forks {
            harnesses()
        } else {
            harnesses_with(&[("FAKE_AGENT_NO_FORK", "1")])
        };
        let world = World::new_with(root.path(), Agents::new(harnesses)).await;
        let (task, first) = world.finish(None, "remember apricots").await;
        let side = world.side_chat(&task).await.unwrap();
        let (_, other) = world.finish(Some(&side), "remember pears").await;
        world
            .on_turn("agents.rewind", &json!(first.turns[0].id))
            .await
            .unwrap();
        world.finish(Some(&task), "remember plums").await;
        world
            .on_turn("agents.rewind", &json!(other.turns[0].id))
            .await
            .unwrap();
        let (_, view) = world.finish(Some(&side), "what did you read").await;
        let read = last_reply(&view);
        assert!(read.contains("[Person] remember apricots"), "{read}");
        assert!(!read.contains("pears") && !read.contains("plums"), "{read}");
    }
}

#[tokio::test]
async fn a_side_chat_discards_an_undelivered_history_on_the_next_rewind() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_NO_FORK", "1")]));
    let world = World::new_with(root.path(), agents).await;
    for keep_one in [false, true] {
        let (task, _) = world.finish(None, "remember apples").await;
        let side = world.side_chat(&task).await.unwrap();
        if keep_one {
            world.finish(Some(&side), "remember cherries").await;
        }
        let (_, pears) = world.finish(Some(&side), "remember pears").await;
        let (_, plums) = world.finish(Some(&side), "remember plums").await;
        world
            .on_turn("agents.rewind", &json!(plums.turns.last().unwrap().id))
            .await
            .unwrap();
        let sent = world
            .send(Some(&side), &format!("flaky after rewind {keep_one}"))
            .await;
        let failed = world.ended(&sent).await;
        assert_eq!(state(&failed, &sent["turn"]), Some(TurnState::Failed));
        world
            .on_turn("agents.rewind", &json!(pears.turns.last().unwrap().id))
            .await
            .unwrap();
        let (_, view) = world.finish(Some(&side), "what did you read").await;
        let read = last_reply(&view);
        assert!(read.contains("[Person] remember apples"), "{read}");
        assert_eq!(
            read.contains("[Side chat] [Person] remember cherries"),
            keep_one,
            "{read}"
        );
        assert!(
            !read.contains("pears") && !read.contains("plums") && !read.contains("flaky"),
            "{read}"
        );
    }
}

#[tokio::test]
async fn a_side_chat_can_switch_harness_before_its_first_prompt() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let world = World::new_with(root.path(), agents).await;
    for (question, first) in [
        ("hello", None),
        ("remember apples", None),
        ("hello", Some("flaky hello")),
        ("hello", Some("/compact")),
    ] {
        let (task, _) = world.finish(None, question).await;
        let side = world.side_chat(&task).await.unwrap();
        if let Some(first) = first {
            let sent = world.send(Some(&side), first).await;
            let ended = world.ended(&sent).await;
            let expected = if first == "/compact" {
                TurnState::Done
            } else {
                TurnState::Failed
            };
            assert_eq!(state(&ended, &sent["turn"]), Some(expected));
        }
        let switch = json!({ "thread": side, "harness": "other" });
        world
            .call(world.person(), "agents.switch", switch)
            .await
            .unwrap();
        let (_, view) = world.finish(Some(&side), "what did you read").await;
        let read = last_reply(&view);
        assert!(read.contains(&format!("[Person] {question}")), "{read}");
        let (_, again) = world.finish(Some(&side), "what did you read").await;
        assert!(!last_reply(&again).contains("<history>"));
    }
}

#[tokio::test]
async fn a_side_chat_takes_its_source_to_another_harness_and_can_rewind_across_both() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = world.finish(None, "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    let switch = |harness: &str| {
        let params = json!({ "thread": side, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };
    let (_, first) = world.finish(Some(&side), "remember cherries").await;
    switch("other").await.unwrap();
    let (_, view) = world.finish(Some(&side), "what did you read").await;
    let read = last_reply(&view);
    assert!(read.contains("[Person] hello"), "{read}");
    assert!(
        read.contains("[Side chat] [Person] remember cherries"),
        "{read}"
    );
    // Neither of these rewinds may try to fork Other's new session
    // using the ID of a reply that only Fake knew.
    for _ in 0..2 {
        let view = world.thread(&side).await;
        world
            .on_turn("agents.rewind", &json!(view.turns[1].id))
            .await
            .unwrap();
        let (_, again) = world.finish(Some(&side), "what did you read").await;
        assert!(last_reply(&again).contains("[Person] remember cherries"));
    }
    world
        .on_turn("agents.rewind", &json!(first.turns[0].id))
        .await
        .unwrap();
    world.finish(Some(&side), "remember pears").await;
    switch("fake").await.unwrap();
    let (_, view) = world.finish(Some(&side), "what did you read").await;
    let read = last_reply(&view);
    assert!(
        read.contains("[Person] hello") && read.contains("pears"),
        "{read}"
    );
    assert!(!read.contains("cherries"), "{read}");
}

/// A switch saves the previous session before it knows the new one can
/// open. A rewind in between must invalidate that parked session too.
#[tokio::test]
async fn a_side_chat_rewound_after_a_failed_switch_forgets_the_parked_session() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = world.finish(None, "hello").await;
    let side = world.side_chat(&task).await.unwrap();
    let (_, first) = world.finish(Some(&side), "remember cherries").await;
    let switch = |harness: &str| {
        let params = json!({ "thread": side, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };
    switch("other").await.unwrap();
    // Simulate the write just before opening Other's session.
    let (sql, _) = store_in(root.path(), world.project);
    let parked = sql.execute(
        "UPDATE agents_threads SET sessions = json_object('fake', json(evidence)), evidence = NULL
         WHERE id = ?1 AND evidence IS NOT NULL",
        [side.as_str().unwrap()],
    );
    assert_eq!(parked.unwrap(), 1);
    world
        .on_turn("agents.rewind", &json!(first.turns[0].id))
        .await
        .unwrap();
    world.finish(Some(&side), "remember pears").await;
    switch("fake").await.unwrap();
    let (_, view) = world.finish(Some(&side), "what did you read").await;
    let read = last_reply(&view);
    assert!(
        read.contains("[Person] hello") && read.contains("pears"),
        "{read}"
    );
    let (_, view) = world.finish(Some(&side), "what do you remember").await;
    assert!(!last_reply(&view).contains("cherries"));
}

/// A side chat is in no list, so what it asks its Person stands on its
/// Task's row, and is answered from there.
#[tokio::test]
async fn what_a_side_chat_asks_stands_on_its_tasks_row() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "remember apples").await;
    let side = world.side_chat(&task).await.unwrap();
    world.stands_said(&task).await;
    let said = world.events_of(&task, "thread.stands").await.len();
    let sent = world.send(Some(&side), "please ask first").await;
    let view = world.until(&side, asking).await;
    let (question, _) = open(&view).unwrap();
    let listed = world.listed(&task).await;
    let found = &listed.asking[0];
    assert_eq!(
        (
            found.item,
            found.asker.as_deref(),
            found.side.map(|id| id.to_string())
        ),
        (
            question,
            Some("Side chat"),
            side.as_str().map(str::to_owned)
        )
    );
    // The engine says it after the change: answered before that, the row
    // would stand as it did, with nothing to say.
    world.stands_said(&task).await;
    let answer = json!({ "item": question, "choice": "allow" });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    let done = |v: &ThreadView| state(v, &sent["turn"]) == Some(TurnState::Done);
    world.until(&side, done).await;
    assert!(world.listed(&task).await.asking.is_empty());
    world.stands_said(&task).await;
    let more = world.events_of(&task, "thread.stands").await.len();
    assert!(more > said, "its Task's row was said again");
}

#[tokio::test]
async fn a_task_is_deleted_with_its_side_chats_once_they_rest() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (task, _) = world.finish(None, "remember apples").await;
    let side = world.side_chat(&task).await.unwrap();
    // Delete can withdraw a queued message. Wait until Fake has taken it.
    let sent = world.waiting(Some(&side)).await;
    world.archive(person, &task, true).await.unwrap();
    let refused = world.delete(person, &task).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "its side chat works");
    world.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    world.ended(&sent).await;
    world.delete(person, &task).await.unwrap();
    let gone = json!({ "thread": side });
    let gone = world.call(person, "agents.task", gone).await.unwrap_err();
    assert_eq!(gone.code, Code::NotFound);
}

/// A Project move starts a new Harness process. Let both read the same
/// sessions, as they do on one machine.
async fn keeps_sessions_in(root: &Path) -> World {
    let sessions = root.join("fake-sessions");
    let env = [("FAKE_AGENT_SESSIONS", sessions.to_str().unwrap())];
    World::new_with(root, Agents::new(harnesses_with(&env))).await
}

/// A named reply about a sub-agent can be the last fork point. The
/// Harness may have restarted both before and after that reply.
#[tokio::test]
async fn a_side_chat_forks_at_a_background_reply_after_a_project_move() {
    let root = tempfile::tempdir().unwrap();
    let work = keeps_sessions_in(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (away, _) = work.beside("Away").await;
    let (task, _) = work.finish(None, "remember apples").await;
    work.move_to(work.person(), &task, home.project)
        .await
        .unwrap();
    home.lanes_end(Some(&task), "sub-agents background", 1)
        .await;
    home.move_to(home.person(), &task, away.project)
        .await
        .unwrap();
    // Both fresh processes can number their first reply the same.
    away.lanes_end(Some(&task), "sub-agents background", 2)
        .await;
    away.move_to(away.person(), &task, work.project)
        .await
        .unwrap();
    let side = work.side_chat(&task).await.unwrap();
    let (_, reply) = work.finish(Some(&side), "what do you remember").await;
    let read = last_reply(&reply);
    assert!(
        read.contains("apples, Started it in the background."),
        "{read}"
    );
    assert_eq!(read.matches("The sub-agents said").count(), 2, "{read}");
    assert!(reply.subagents.is_empty());
}

/// The Task's sessions and every tab go together, including one that
/// has not yet forked at a reply. Only the Task appears in the list.
#[tokio::test]
async fn a_task_moves_with_its_side_chats_and_their_sessions() {
    let root = tempfile::tempdir().unwrap();
    let work = keeps_sessions_in(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (task, _) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    work.finish(Some(&side), "remember cherries").await;
    let (_, (session, process)) = ask_session(&work, Some(&side)).await;
    let shot = work
        .attach(person, "image/png", PNG, Some("side.png"))
        .await
        .unwrap();
    let with_image = json!({ "thread": side, "text": "what is this", "images": [shot["id"]] });
    let sent = work.call(person, "agents.send", with_image).await.unwrap();
    let before = work.ended(&sent).await;
    work.finish(Some(&task), "remember pears").await;
    let latest = work.side_chat(&task).await.unwrap();
    assert_ne!(side, latest);
    let refused = work.move_to(person, &side, home.project).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict, "not on its own");

    work.move_to(person, &task, home.project).await.unwrap();
    assert_eq!(home.all_listed().await, std::slice::from_ref(&task));
    assert!(work.all_listed().await.is_empty());
    assert_eq!(home.side_chat(&task).await.unwrap(), latest);
    for tab in [&side, &latest] {
        let gone = work
            .call(person, "agents.task", json!({ "thread": tab }))
            .await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
        assert_eq!(json!(home.thread(tab).await.side_of), task);
    }
    let view = home.thread(&side).await;
    assert!(texts(&view).starts_with(&texts(&before)));
    let image = home
        .call(person, "agents.image", json!({ "image": shot["id"] }))
        .await
        .unwrap();
    assert_eq!(BASE64.decode(image["data"].as_str().unwrap()).unwrap(), PNG);
    let (_, (again, there)) = ask_session(&home, Some(&side)).await;
    assert_eq!(again, session);
    assert_ne!(process, there);
    let (_, earlier) = home.finish(Some(&side), "what do you remember").await;
    assert_eq!(
        last_reply(&earlier),
        "message: I remember: apples, cherries."
    );
    let (_, later) = home.finish(Some(&latest), "what do you remember").await;
    assert_eq!(last_reply(&later), "message: I remember: apples, pears.");
    let (_, main) = home.finish(Some(&task), "what do you remember").await;
    assert_eq!(last_reply(&main), "message: I remember: apples, pears.");
}

#[tokio::test]
async fn a_task_stays_when_one_of_its_side_chats_asks_or_works() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (task, _) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    // A queued turn can move. Both refusals must precede arrival (#5143).
    for asks in [false, true] {
        let sent = if asks {
            let sent = work.send(Some(&side), "please ask first").await;
            work.until(&side, asking).await;
            sent
        } else {
            work.waiting(Some(&side)).await
        };
        let refused = work.move_to(person, &task, home.project).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict);
        assert_eq!(work.all_listed().await, std::slice::from_ref(&task));
        assert_eq!(work.side_chat(&task).await.unwrap(), side);
        assert!(home.facts("thread.arrived").await.is_empty());
        assert!(work.facts("thread.left").await.is_empty());
        work.on_turn("agents.stop", &sent["turn"]).await.unwrap();
        work.ended(&sent).await;
    }
    work.move_to(person, &task, home.project).await.unwrap();
    assert_eq!(home.side_chat(&task).await.unwrap(), side);
}

#[tokio::test]
async fn a_move_does_not_release_the_persons_hold_on_a_side_chat() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (task, _) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    let first = work.waiting(Some(&side)).await;
    let waits = work.send(Some(&side), "and then this").await;
    work.on_turn("agents.stop", &first["turn"]).await.unwrap();
    assert!(work.ended(&first).await.held);
    work.move_to(person, &task, home.project).await.unwrap();
    let view = home.thread(&side).await;
    assert!(view.held);
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));
    home.call(person, "agents.resume", json!({ "thread": side }))
        .await
        .unwrap();
    assert_eq!(
        state(&home.ended(&waits).await, &waits["turn"]),
        Some(TurnState::Done)
    );
}

#[tokio::test]
async fn a_side_chat_can_move_with_a_session_the_task_used_before_a_switch() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(fake_and_other(&kept.path().join("recordings")));
    let work = World::new_with(root.path(), agents).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (task, _) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    let switch = json!({ "thread": task, "harness": "other" });
    work.call(person, "agents.switch", switch).await.unwrap();
    work.finish(Some(&task), "remember pears").await;
    work.move_to(person, &task, home.project).await.unwrap();
    assert_eq!(json!(home.thread(&side).await.side_of), task);
    assert_eq!(home.all_listed().await, [task]);
}

#[tokio::test]
async fn an_unopened_side_chat_moves_even_when_its_task_cleared_the_source_session() {
    let root = tempfile::tempdir().unwrap();
    let work = keeps_sessions_in(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (task, _) = work.finish(None, "remember apples").await;
    let old = work.side_chat(&task).await.unwrap();
    work.finish(Some(&task), "remember later").await;
    work.finish(Some(&task), "/clear").await;
    work.finish(Some(&task), "remember pears").await;
    work.move_to(work.person(), &task, home.project)
        .await
        .unwrap();
    let side = home.side_chat(&task).await.unwrap();
    assert_ne!(side, old);
    let (sql, _) = store_in(root.path(), home.project);
    let pending: Option<String> = sql
        .query_row(
            "SELECT evidence FROM agents_threads WHERE id = ?1",
            [old.as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    assert!(pending.is_none(), "the old session stayed behind");
    // The old tab still knows the Task only through its own cutoff.
    let (_, read) = ask_read(&home, &old).await;
    assert!(read.contains("[Person] remember apples"), "{read}");
    assert!(
        !read.contains("remember later") && !read.contains("pears"),
        "{read}"
    );
    let (_, fresh) = home.finish(Some(&side), "what do you remember").await;
    assert_eq!(last_reply(&fresh), "message: I remember: pears.");
}

#[tokio::test]
async fn a_side_chat_keeps_links_to_its_task_local_when_both_move() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.finish(None, "other").await;
    let (task, _) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    work.send(Some(&side), "wait").await;
    let at_work = work
        .until(&side, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    for recipient in [&task, &other] {
        let tell = json!({ "thread": recipient, "project": work.project, "text": "noted" });
        work.call(agent_of(&at_work), "agents.tell", tell)
            .await
            .unwrap();
    }
    work.rests(&side).await;
    // The first tell starts a second turn on the Task. Both tabs
    // must be at rest before the move takes its snapshot.
    work.until(&task, settled(2)).await;
    assert_eq!(
        sent_named(&work.thread(&side).await),
        [(None, None), (None, None)]
    );
    work.move_to(work.person(), &task, home.project)
        .await
        .unwrap();
    assert_eq!(
        sent_named(&home.thread(&side).await),
        [(None, None), (Some("Work".to_owned()), None)]
    );
    // The pair is still local on a second machine. The other Task stayed behind.
    let away = tempfile::tempdir().unwrap();
    let there = World::new(away.path()).await;
    move_across(&home, &there, &task).await.unwrap();
    let left = (Some("Work".to_owned()), Some("m1pro".to_owned()));
    assert_eq!(sent_named(&there.thread(&side).await), [(None, None), left]);
}

#[tokio::test]
async fn a_side_chat_and_its_task_do_not_wake_each_other_as_they_move() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (task, main) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    let (_, chat) = work.finish(Some(&side), "remember pears").await;
    let (other, external) = work.finish(None, "hello").await;
    for (from, on) in [(&main, &side), (&chat, &task), (&external, &task)] {
        let wait = json!({ "task": on });
        work.call(agent_of(from), "agents.wait", wait)
            .await
            .unwrap();
    }
    work.move_to(work.person(), &task, home.project)
        .await
        .unwrap();
    assert_eq!(home.thread(&task).await.turns.len(), 1);
    assert_eq!(home.thread(&side).await.turns.len(), 1);
    let told = work.until(&other, settled(2)).await;
    assert!(
        agent_reads(&told)
            .iter()
            .any(|text| text.contains("moved to the Project"))
    );
}

#[tokio::test]
async fn only_the_side_chat_has_a_turn_to_resume_when_the_task_moved_on() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    let work = World::new_with(root.path(), carrier.agents()).await;
    let (home, _) = work.beside("Home").await;
    let (task, _) = work.finish(None, "remember apples").await;
    let side = work.side_chat(&task).await.unwrap();
    work.finish(Some(&side), "hello").await;
    let turn = waiting_turn(root.path(), &work, &side);
    work.move_to(work.person(), &task, home.project)
        .await
        .unwrap();
    assert_eq!(carrier.next().await, "rest");
    assert!(home.thread(&side).await.held);
    assert!(!home.thread(&task).await.held);
    let (sql, _) = store_in(root.path(), home.project);
    let id: String = sql
        .query_row(
            "SELECT id FROM agents_landed WHERE thread = ?1",
            [task.as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    let moved = json!({ "move": id });
    home.call(home.person(), "agents.moved_on", moved)
        .await
        .unwrap();
    let view = home
        .until(&side, |v| state(v, &turn) == Some(TurnState::Done))
        .await;
    assert!(!view.held);
    assert_eq!(home.thread(&task).await.turns.len(), 1);
}
