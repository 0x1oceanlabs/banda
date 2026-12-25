use super::*;

#[tokio::test]
async fn the_host_wakes_a_thread_as_its_time_comes_once_with_that_time() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let until = banda_kernel::now_ms() + 300;
    world
        .later(world.person(), &thread, Some(until))
        .await
        .unwrap();
    let mut woke = None;
    for _ in 0..100 {
        woke = world.later_of(&thread).await.unwrap().woke;
        if woke.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let woke = woke.expect("its time woke it");
    assert_eq!((woke.by, woke.at), (Wake::Time, until));
    let facts = world.facts("thread.woke").await;
    let payloads: Vec<_> = facts.into_iter().map(|event| event.payload).collect();
    assert_eq!(
        payloads,
        [json!({ "thread": thread, "by": "time", "at": until, "person": world.owner })]
    );
}

#[tokio::test]
async fn a_later_puts_a_thread_away_until_its_time_and_the_list_says_so() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let until = in_an_hour();
    let person = world.person();
    world.later(person, &thread, Some(until)).await.unwrap();
    let listed = world.later_of(&thread).await.unwrap();
    assert_eq!(
        (listed.until, listed.by, listed.woke),
        (Some(until), person, None)
    );
    let past = world
        .later(person, &thread, Some(banda_kernel::now_ms() - 1))
        .await;
    assert!(past.is_err(), "a time gone is refused");
    let idle = world.later(person, &thread, None).await;
    assert!(idle.is_err(), "only a Task at work sleeps until it is done");

    // Woken by hand, it stays awake, and waking it again does nothing.
    let wake = json!({ "thread": thread });
    world
        .call(person, "agents.wake", wake.clone())
        .await
        .unwrap();
    let woke = world.later_of(&thread).await.unwrap().woke;
    assert_eq!(woke.map(|w| w.by), Some(Wake::Woken));
    world.call(person, "agents.wake", wake).await.unwrap();
    assert_eq!(world.later_of(&thread).await.unwrap().woke, woke);
}

#[tokio::test]
async fn a_thread_that_asks_may_be_put_off_and_a_new_question_wakes_one_early() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let asks = &sent["task"];
    world.until(asks, asking).await;
    // Put off while it asks (ADR 0098, decision 11), it sleeps with the
    // same question, and still cannot be archived.
    world
        .later(world.person(), asks, Some(in_an_hour()))
        .await
        .unwrap();
    let later = world.later_of(asks).await.unwrap();
    assert_eq!((later.until.is_some(), later.woke), (true, None));
    let archived = world.archive(world.person(), asks, true).await;
    assert!(archived.is_err(), "a Task that asks is never archived");
    // Its Agent does not hide its own question; its Person's answer wakes
    // it.
    let view = world.until(asks, asking).await;
    let hides = world.later(agent_of(&view), asks, None).await;
    assert!(hides.is_err(), "its Agent leaves its question in sight");
    let question = open(&view).unwrap().0;
    let answer = json!({ "item": question, "choice": "allow" });
    world
        .call(world.person(), "agents.answer", answer)
        .await
        .unwrap();
    assert_eq!(world.woke(asks).await, Some(Wake::Message));

    // Another Thread's Agent writes to a sleeping one, which then asks.
    let (writer, writing) = world.finish(None, "hello").await;
    let (sleeper, _) = world.finish(None, "hi there").await;
    world
        .later(world.person(), &sleeper, Some(in_an_hour()))
        .await
        .unwrap();
    world
        .write(agent_of(&writing), Some(&sleeper), "please ask first")
        .await
        .unwrap();
    world.until(&sleeper, asking).await;
    assert_eq!(world.woke(&sleeper).await, Some(Wake::Question));
    assert!(world.later_of(&writer).await.is_none());
}

#[tokio::test]
async fn someday_is_a_persons_and_the_end_of_its_turn_leaves_it_asleep() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait for me").await;
    let thread = &sent["task"];
    world
        .until(thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Running)
        })
        .await;
    let (_, view) = world.finish(None, "hello").await;
    let own = json!({ "someday": true });
    let agents = world.call(agent_of(&view), "agents.later", own).await;
    assert!(agents.is_err(), "Someday is its Person's");
    let someday = json!({ "thread": thread, "someday": true });
    let both = json!({ "thread": thread, "someday": true, "after": "1h" });
    let both = world.call(world.person(), "agents.later", both).await;
    assert!(both.is_err(), "Someday has no time");
    world
        .call(world.person(), "agents.later", someday)
        .await
        .unwrap();
    let later = world.later_of(thread).await.unwrap();
    assert_eq!((later.someday, later.until), (true, None));
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world.until(thread, settled(1)).await;
    assert_eq!(
        world.woke(thread).await,
        None,
        "Someday never wakes by itself"
    );
    let later = world.facts("thread.later").await;
    assert_eq!(later.last().unwrap().payload["someday"], json!(true));
}

#[tokio::test]
async fn a_thread_at_work_put_off_until_done_wakes_when_its_turn_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait for me").await;
    let thread = &sent["task"];
    world
        .until(thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Running)
        })
        .await;
    world.later(world.person(), thread, None).await.unwrap();
    assert_eq!(world.later_of(thread).await.unwrap().until, None);
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world.until(thread, settled(1)).await;
    assert_eq!(world.woke(thread).await, Some(Wake::Done));
}

#[tokio::test]
async fn its_persons_message_or_a_failure_wakes_a_put_off_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (writer, writing) = world.finish(None, "hello").await;
    let (thread, _) = world.finish(None, "hi there").await;
    let person = world.person();
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world.send(Some(&thread), "one more thing").await;
    assert_eq!(world.woke(&thread).await, Some(Wake::Message));

    world.until(&thread, settled(2)).await;
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.woke(&thread).await, None);
    world
        .write(agent_of(&writing), Some(&thread), "fail now")
        .await
        .unwrap();
    world.until(&thread, settled(3)).await;
    assert_eq!(world.woke(&thread).await, Some(Wake::Failure));
    assert!(world.later_of(&writer).await.is_none());
}

#[tokio::test]
async fn its_person_sees_a_thread_that_woke_by_itself_once_then_dismisses_it() {
    use banda_agents::model::WokeSeen;
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, writing) = world.finish(None, "hello").await;
    let (thread, _) = world.finish(None, "hi there").await;
    let person = world.person();
    let see = |seen: &str| json!({ "thread": thread, "seen": seen });
    let seen_of = |later: Option<banda_agents::model::Later>| later.unwrap().woke_seen;

    // Asleep, there is nothing to see.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), None);

    // Woken by its Person's own message, they know already.
    world.send(Some(&thread), "one more thing").await;
    world.until(&thread, settled(2)).await;
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), None);

    // Woken by a failure, it is seen, then dismissed, and never back.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world
        .write(agent_of(&writing), Some(&thread), "fail now")
        .await
        .unwrap();
    world.until(&thread, settled(3)).await;
    assert_eq!(world.woke(&thread).await, Some(Wake::Failure));
    let refused = world
        .call(agent_of(&writing), "agents.see_woke", see("seen"))
        .await;
    assert!(refused.is_err(), "only a Person marks a Task");
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), Some(WokeSeen::Seen));
    world
        .call(person, "agents.see_woke", see("dismissed"))
        .await
        .unwrap();
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(
        seen_of(world.later_of(&thread).await),
        Some(WokeSeen::Dismissed)
    );

    // A new Later has seen nothing of its own waking.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), None);
}

#[tokio::test]
async fn an_agent_puts_off_only_its_own_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (mine, view) = world.finish(None, "hello").await;
    let (other, _) = world.finish(None, "hi there").await;
    let agent = agent_of(&view);
    let theirs = world.later(agent, &other, Some(in_an_hour())).await;
    assert!(theirs.is_err(), "another Task is its Person's to put off");
    world.later(agent, &mine, Some(in_an_hour())).await.unwrap();
    assert_eq!(world.later_of(&mine).await.unwrap().by, agent);
}

#[tokio::test]
async fn a_later_that_goes_on_tries_its_failed_turn_again_as_its_time_comes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = failing(&world, "flaky please").await;
    let thread = &sent["task"];
    let alone = json!({ "thread": thread, "resume": true });
    let refused = world.call(world.person(), "agents.later", alone).await;
    assert!(refused.is_err(), "it goes on at a time");
    let soon = json!({ "thread": thread, "resume": true, "until": banda_kernel::now_ms() + 300 });
    world
        .call(world.person(), "agents.later", soon)
        .await
        .unwrap();
    let view = world
        .until(thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    assert_eq!(view.turns[0].state, TurnState::Failed);
    let later = world.later_of(thread).await.unwrap();
    assert_eq!(later.resume, None, "it went on once");
    assert_eq!(
        later.woke.map(|w| w.by),
        Some(Wake::Time),
        "and its time woke it"
    );
    let (done, _) = world.finish(None, "hello").await;
    let nothing_failed =
        json!({ "thread": done, "resume": true, "until": banda_kernel::now_ms() + 60_000 });
    let refused = world
        .call(world.person(), "agents.later", nothing_failed)
        .await;
    assert!(refused.is_err(), "no failed turn to go on with");
}

#[tokio::test]
async fn undo_of_archive_restores_a_retry_of_that_turn_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = failing(&world, "fail now").await;
    let thread = &sent["task"];
    let until = in_an_hour();
    let person = world.person();
    let restore = json!({ "thread": thread, "until": until, "resume_turn": sent["turn"] });
    let later = json!({ "thread": thread, "until": until, "resume": true });
    world.call(person, "agents.later", later).await.unwrap();
    world.archive(person, thread, true).await.unwrap();
    world.archive(person, thread, false).await.unwrap();
    world
        .call(person, "agents.later", restore.clone())
        .await
        .unwrap();
    let kept = world.later_of(thread).await.unwrap();
    assert_eq!(kept.resume, Some(view.turns[0].id));
    assert_eq!(kept.until, Some(until));
    assert_eq!(kept.woke, None);

    // While Undo was there, another turn failed. Never schedule that
    // one in its place or change a Later chosen since.
    let next = world.send(Some(thread), "/clear and go on").await;
    world
        .until(thread, |v| {
            state(v, &next["turn"]) == Some(TurnState::Failed)
        })
        .await;
    let agent = Participant::Agent(world.listed(thread).await.agent);
    let refused = world
        .call(agent, "agents.later", restore.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    world
        .later(person, thread, Some(until + 1_000))
        .await
        .unwrap();
    let refused = world
        .call(person, "agents.later", restore)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    let kept = world.later_of(thread).await.unwrap();
    assert_eq!(kept.until, Some(until + 1_000));
    assert_eq!(kept.resume, None);
}

#[tokio::test]
async fn undo_of_archive_cannot_put_a_turn_that_went_again_back_on_later() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = failing(&world, "flaky please").await;
    let thread = &sent["task"];
    let turn = &sent["turn"];
    world.on_turn("agents.retry", turn).await.unwrap();
    world
        .until(thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    let person = world.person();
    world.archive(person, thread, true).await.unwrap();
    let restore = json!({ "thread": thread, "until": in_an_hour(), "resume_turn": turn });
    let refused = world
        .call(person, "agents.later", restore)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(world.listed(thread).await.is_archived());
    assert!(world.later_of(thread).await.is_none());
}

#[tokio::test]
async fn an_agent_puts_off_its_own_thread_for_a_while() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (mine, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let before = banda_kernel::now_ms();
    world
        .call(agent, "agents.later", json!({ "after": "30m" }))
        .await
        .unwrap();
    let later = world.later_of(&mine).await.unwrap();
    let until = later.until.unwrap();
    assert!(
        (before + 1_800_000..before + 1_810_000).contains(&until),
        "{until}"
    );
    assert_eq!(later.by, agent);
    let put_off = |who, params| world.call(who, "agents.later", params);
    let refused = put_off(world.person(), json!({ "after": "30m" })).await;
    assert!(refused.is_err(), "a Person names the Task");
    let refused = put_off(agent, json!({ "after": "soon" })).await;
    assert!(refused.is_err(), "no while it reads");
    let both = json!({ "after": "2h", "until": until });
    assert!(
        put_off(agent, both).await.is_err(),
        "after or until, not both"
    );
    // A year at most, and only the field's numbers: none overflows.
    for after in ["inf h", "1e300 d", "99999999999999999999d", "366d"] {
        let refused = put_off(agent, json!({ "after": after })).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{after}");
    }
    let past_a_year = banda_kernel::now_ms() + 400 * 86_400_000;
    for until in [past_a_year, i64::MAX] {
        let refused = put_off(agent, json!({ "until": until })).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{until}");
    }
    // It starts no turn: going on by itself is its Person's alone.
    let resume = json!({ "after": "2h", "resume": true });
    let refused = put_off(agent, resume).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.later_of(&mine).await.unwrap().until, Some(until));
    // Its own, by default, it wakes too.
    world.call(agent, "agents.wake", json!({})).await.unwrap();
    let woke = world.later_of(&mine).await.unwrap().woke;
    assert_eq!(woke.map(|w| w.by), Some(Wake::Woken));
    let refused = world.call(world.person(), "agents.wake", json!({})).await;
    assert_eq!(
        refused.unwrap_err().code,
        Code::Invalid,
        "a Person names it"
    );
}

#[tokio::test]
async fn an_agent_leaves_its_persons_later_that_goes_on_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let sent = world.send(Some(&thread), "flaky please").await;
    let failed = |v: &ThreadView| state(v, &sent["turn"]) == Some(TurnState::Failed);
    world.until(&thread, failed).await;
    let thread = &thread;
    let until = in_an_hour();
    let goes_on = json!({ "thread": thread, "resume": true, "until": until });
    world
        .call(world.person(), "agents.later", goes_on)
        .await
        .unwrap();

    // Put off again or woken, it would not go on: that is its Person's.
    for (method, params) in [
        ("agents.later", json!({ "after": "5m" })),
        ("agents.wake", json!({})),
    ] {
        let refused = world.call(agent, method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}: {refused:?}");
    }
    let later = world.later_of(thread).await.unwrap();
    assert_eq!((later.until, later.woke), (Some(until), None));
    assert!(later.resume.is_some(), "it still goes on");

    // Woken by its Person, it goes on no more, and is the Agent's again.
    world
        .call(world.person(), "agents.wake", json!({ "thread": thread }))
        .await
        .unwrap();
    let again = json!({ "after": "5m" });
    world.call(agent, "agents.later", again).await.unwrap();
    assert_eq!(world.later_of(thread).await.unwrap().by, agent);
}
