use super::*;

#[tokio::test]
async fn a_usage_limit_says_when_it_resets() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = failing(&world, "over the limit").await;
    let Some(Failure::UsageLimit {
        until: Some(until), ..
    }) = view.turns[0].failure
    else {
        panic!("a usage limit with its reset: {:?}", view.turns[0]);
    };
    let in_an_hour = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
        + 3_600_000;
    assert!((until - in_an_hour).abs() < 60_000, "{until}");
    assert_eq!(
        view.turns[0].reason.as_deref(),
        Some("You've hit your limit."),
        "in the Harness's own words"
    );
}

/// The turn says it to its Harness's account too, by which a new Task starts
/// on another (#5566), till one goes through; a command that does asks no
/// model, so it says nothing.
#[tokio::test]
async fn a_turn_a_limit_stopped_puts_its_account_out_till_one_goes_through() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let out = async || {
        let starts =
            (world.kernel).call(world.person(), "harnesses.starts_on", None, None, json!({}));
        starts.await.unwrap()["starts"]["out"].clone()
    };
    assert_eq!(out().await, Value::Null);
    let (_, view) = failing(&world, "over the limit").await;
    let Some(Failure::UsageLimit { until, .. }) = view.turns[0].failure else {
        panic!("a usage limit: {:?}", view.turns[0]);
    };
    assert_eq!(out().await["until"], json!(until));
    assert_eq!(out().await["account"], Value::Null);
    world.finish(None, "/compact").await;
    assert_eq!(out().await["until"], json!(until));
    world.finish(None, "hello").await;
    assert_eq!(out().await, Value::Null);

    // One on hold, or with a billing issue, is out too: it says which, and
    // no time.
    for (says, account) in [
        ("on hold", AccountStop::OnHold),
        ("billing issue", AccountStop::Billing),
    ] {
        let (_, view) = failing(&world, says).await;
        let (until, account) = (None, Some(account));
        let failure = Some(Failure::UsageLimit { until, account });
        assert_eq!(view.turns[0].failure, failure);
        assert_eq!(out().await["account"], json!(account));
        assert_eq!(out().await["until"], Value::Null);
        world.finish(None, "hello").await;
        assert_eq!(out().await, Value::Null);
    }
}

/// A limit of the one model it ran says nothing of the next Task, which
/// starts on another as `agents.toml` says (#5570).
#[tokio::test]
async fn a_limit_of_one_model_puts_its_account_out_for_that_one_alone() {
    let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let world = World::new_with(root.path(), agents).await;
    let starts_with = |model: &str| {
        let says = format!("[start.fake]\nmodel = \"{model}\"\n");
        std::fs::write(config.path().join("agents.toml"), says).unwrap();
    };
    let out_for = async |asked: Value| {
        let starts = (world.kernel).call(world.person(), "harnesses.starts_on", None, None, asked);
        !starts.await.unwrap()["starts"]["out"].is_null()
    };
    let out = async || out_for(json!({})).await;
    let picks = |model: &str| json!({ "picked": { "harness": "fake", "model": model } });
    starts_with("smart");
    failing(&world, "this model's limit").await;
    assert!(out().await);
    // One picked for the Task goes before the file's; one the account names
    // otherwise goes by its words.
    assert!(!out_for(picks("fast")).await);
    assert!(out_for(picks("fake-smart-2")).await);
    starts_with("fast");
    assert!(!out().await);
    assert!(out_for(picks("smart")).await);
    assert!(!out_for(picks("fast")).await);
    // One that goes through on the other shows no room of the first.
    world.finish(None, "hello").await;
    starts_with("smart");
    assert!(out().await);
    world.finish(None, "hello").await;
    assert!(!out().await);
}

#[tokio::test]
async fn a_notice_from_the_harness_joins_the_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "warn me").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(
        texts(&view)[1..],
        [
            "notice: The model is busy. The Harness tries again.",
            "thought: Reading the request.",
            "message: You said: warn me",
        ]
    );
}

/// What git did from a Thread's card, as a commit: the Thread shows it at
/// once, and its Agent reads it before its next message, and again in a
/// turn of that message tried again.
#[tokio::test]
async fn what_git_did_from_the_card_shows_at_once_and_goes_before_the_next_prompt() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let committed = "Committed 1 file on main: “Add a” (abc1234).";
    let acted = json!({ "thread": thread, "notice": committed });
    world.call(world.person(), "git.say", acted).await.unwrap();
    let view = world
        .until(&thread, |v| last_reply(v) == format!("notice: {committed}"))
        .await;
    assert_eq!(view.turns.len(), 1, "it starts no turn");

    // A slash command goes as it is; the next message takes it along, and
    // its turn tried again sends it again.
    let (_, view) = world.finish(Some(&thread), "/compact").await;
    assert_eq!(last_reply(&view), "message: You said: /compact");
    let sent = world.send(Some(&thread), "flaky go on").await;
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Failed)
        })
        .await;
    let retried = world
        .call(
            world.person(),
            "agents.retry",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &retried["turn"]) == Some(TurnState::Done)
        })
        .await;
    let said = last_reply(&view);
    assert!(
        said.starts_with("message: You said: Since your last turn, Banda told your Person this"),
        "{said}"
    );
    assert!(
        said.ends_with(&format!("\n- {committed}\n\nflaky go on")),
        "{said}"
    );
    let (_, view) = world.finish(Some(&thread), "again").await;
    assert_eq!(last_reply(&view), "message: You said: again", "only once");
}

/// A notice whose write rolled back stays ahead of the next one (#4012).
/// A malformed line, on the other hand, is deliberately passed over.
#[test]
fn a_failed_notice_is_kept_before_the_next_one_and_only_once() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (thread, _) = world.finish(None, "hello").await;
            let (sql, _) = store_in(root.path(), world.project);
            sql.execute_batch(
                "CREATE TRIGGER fail_notice BEFORE INSERT ON agents_items
                 WHEN instr(NEW.body, 'first notice') > 0
                 BEGIN SELECT RAISE(ABORT, 'no space'); END;",
            )
            .unwrap();
            for notice in ["first notice", "two\nlines", "next notice"] {
                let acted = json!({ "thread": thread, "notice": notice });
                world.call(world.person(), "git.say", acted).await.unwrap();
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
            assert!(notices(&world.thread(&thread).await).is_empty());
            sql.execute_batch("DROP TRIGGER fail_notice").unwrap();
            let view = world.until(&thread, |v| notices(v).len() >= 2).await;
            assert_eq!(notices(&view), ["first notice", "next notice"]);
            thread
        },
        async |world, thread| {
            let acted = json!({ "thread": thread, "notice": "after restart" });
            world.call(world.person(), "git.say", acted).await.unwrap();
            let view = world.until(&thread, |v| notices(v).len() >= 3).await;
            assert_eq!(
                notices(&view),
                ["first notice", "next notice", "after restart"]
            );
        },
    );
}

/// Which machine the Person writes from goes before the message only
/// when it is not the one the session was told of, and the Thread shows
/// the message as written (ADR 0122).
#[tokio::test]
async fn the_agent_reads_which_machine_its_person_writes_from_once_it_changes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let mac = json!({ "machine": "MacBook\u{202E} Pro\u{7}", "here": false });
    let arc = json!({ "machine": "arc", "here": true });
    let said = async |text: &str, from: Option<&Value>| {
        let mut params = json!({ "thread": thread, "text": text });
        if let Some(from) = from {
            params["from"] = from.clone();
        }
        let sent = world
            .call(world.person(), "agents.send", params)
            .await
            .unwrap();
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await;
        let shown = texts(&view).contains(&format!("message: {text}"));
        (shown, last_reply(&view))
    };

    // A command runs as it is, and tells the session of no machine.
    let (_, read) = said("/compact", Some(&mac)).await;
    assert_eq!(read, "message: You said: /compact");
    let (shown, read) = said("what did you read", Some(&mac)).await;
    assert!(shown, "the Task shows it as written");
    assert!(
        read.contains(
            " read: Your Person writes this from their machine \"MacBook Pro\", not from this one"
        ),
        "{read}"
    );
    assert!(read.ends_with("\n\nwhat did you read"), "{read}");
    let (_, read) = said("what did you read", Some(&mac)).await;
    assert!(
        read.ends_with(" read: what did you read"),
        "the same machine says nothing: {read}"
    );
    let (_, read) = said("what did you read", Some(&arc)).await;
    assert!(
        read.ends_with(
            " read: Your Person writes this from this machine, \"arc\", again.\n\nwhat did you read"
        ),
        "{read}"
    );
}

/// A tab the Person lent the Thread, as the browser says it: the Thread
/// shows its line at once, and its Agent reads it before its next message
/// (ADR 0083, decision 4).
#[tokio::test]
async fn a_tab_lent_to_the_thread_shows_at_once_and_goes_before_the_next_prompt() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let lent = "You lent this Task a tab · “Fix login redirect #598”";
    let told = json!({ "thread": thread, "notice": lent });
    world
        .call(world.person(), "browser.say", told)
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| last_reply(v) == format!("notice: {lent}"))
        .await;
    assert_eq!(view.turns.len(), 1, "it starts no turn");

    let (_, view) = world.finish(Some(&thread), "read the review").await;
    let said = last_reply(&view);
    assert!(
        said.starts_with("message: You said: Since your last turn, Banda told your Person this"),
        "{said}"
    );
    assert!(
        said.ends_with(&format!("\n- {lent}\n\nread the review")),
        "{said}"
    );
}

/// An App takes back what it asked, as the browser does once every tab
/// it asked on closed (#1949): the Question closes unanswered, and the
/// Task asks no more. Only its own open Question.
#[tokio::test]
async fn an_app_takes_back_its_question_and_the_task_asks_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let ask = ItemId::new();
    let choices = json!([{ "id": "once", "name": "Once", "allows": true, "always": false }]);
    let asked = json!({ "thread": thread, "ask": ask, "title": "Let it use github.com?", "choices": choices });
    world.call(agent, "browser.asked", asked).await.unwrap();
    world.until(&thread, |v| asked_of(v, ask).is_some()).await;
    assert_eq!(world.listed(&thread).await.asking.len(), 1, "the Task asks");

    // Another App's ID, or one of no Question, closes nothing.
    let unasked = |ask: Value| json!({ "thread": thread, "ask": ask });
    world
        .call(agent, "browser.unasked", unasked(json!(ItemId::new())))
        .await
        .unwrap();
    world
        .call(agent, "browser.unasked", unasked(json!(ask)))
        .await
        .unwrap();
    world
        .until(&thread, |v| asked_of(v, ask) == Some(QuestionState::Closed))
        .await;
    assert_eq!(
        world.events_of(&thread, "question.closed").await,
        [json!({ "item": ask })]
    );
    assert!(
        world.listed(&thread).await.asking.is_empty(),
        "it asks no more"
    );
    // Taken back again, it closes once.
    world
        .call(agent, "browser.unasked", unasked(json!(ask)))
        .await
        .unwrap();
    world.finish(Some(&thread), "go on").await;
    assert_eq!(world.events_of(&thread, "question.closed").await.len(), 1);
}

/// An App asks the Person in a Task, as the browser does of a site in a
/// machine's tab (ADR 0132, decision 5): an ordinary Question that no
/// Harness waits for and that outlives its turn, and the Agent hears what
/// they chose once the App says it acted (`asks.rs`).
#[tokio::test]
async fn an_app_asks_in_a_task_and_its_agent_hears_the_answer_once_the_app_acted() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let turn = view.turns[0].id;
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let ask = ItemId::new();
    let choice = |id: &str, name: &str, allows: bool| json!({ "id": id, "name": name, "allows": allows, "always": false });
    let choices = json!([
        choice("once", "Once", true),
        choice("always", "Always", true),
        choice("deny", "Deny", false)
    ]);
    let title = "Let this Task use github.com in its browser on arc?";
    let note = "Once is for this Task, until Banda restarts.";
    let asks = |ask: Value, thread: Value, choices: Value| {
        let asked = json!({ "thread": thread, "ask": ask, "title": title, "note": note, "choices": choices });
        world.call(agent, "browser.asked", asked)
    };
    // One that offers no answer, or names no Task of the Project, asks
    // nothing.
    asks(json!(ItemId::new()), thread.clone(), json!([]))
        .await
        .unwrap();
    asks(json!(ItemId::new()), json!(ItemId::new()), choices.clone())
        .await
        .unwrap();
    asks(json!(ask), thread.clone(), choices.clone())
        .await
        .unwrap();
    // Asked again by the same ID, it is asked once.
    asks(json!(ask), thread.clone(), choices.clone())
        .await
        .unwrap();
    let view = world.until(&thread, |v| asked(v).is_some()).await;
    let questions: Vec<&Item> = (view.items.iter())
        .filter(|item| matches!(item.body, Body::Question { .. }))
        .collect();
    assert_eq!(questions.len(), 1, "{:?}", texts(&view));
    let question = questions[0];
    assert_eq!(
        (question.id, question.turn, question.author),
        (ask, Some(turn), agent)
    );
    assert!(matches!(
        &question.body,
        Body::Question { title: t, app: Some(app), note: Some(n), .. }
            if t == title && app == "browser" && n == note
    ));
    let said = world.events_of(&thread, "question.asked").await;
    assert_eq!(said.len(), 1);
    assert_eq!(
        (&said[0]["item"], &said[0]["app"], &said[0]["note"]),
        (&json!(ask), &json!("browser"), &json!(note))
    );
    assert_eq!(world.listed(&thread).await.asking.len(), 1, "the Task asks");

    // The Agent ends its turn to wait, and another: the Question waits on.
    let (_, view) = world.finish(Some(&thread), "go on").await;
    assert_eq!(asked(&view), Some((ask, None)));
    // What its App says before the answer, the Agent does not hear.
    let heard = |says: &str| {
        let heard = json!({ "thread": thread, "ask": ask, "says": says });
        world.call(world.person(), "browser.heard", heard)
    };
    heard("too early").await.unwrap();
    // The App's facts are read by one listener, in order, apart from the
    // call: a Question asked in another Task after the early word shows
    // once the listener is past it, so the answer comes after it (#3047).
    let (other, _) = world.finish(None, "hi there").await;
    asks(json!(ItemId::new()), other.clone(), choices.clone())
        .await
        .unwrap();
    world.until(&other, |v| asked(v).is_some()).await;

    world.answer(ask, "once").await;
    assert_eq!(
        world.events_of(&thread, "question.answered").await,
        [json!({ "item": ask, "choice": "once" })]
    );
    // Once its App acted, the Agent hears it as its Person's message,
    // which starts a turn.
    let says = "github.com: allowed once. Carry on.";
    heard(says).await.unwrap();
    let view = world
        .until(&thread, |v| {
            v.turns.len() == 3 && v.turns[2].state == TurnState::Done
        })
        .await;
    let told: Vec<&Item> = (view.items.iter())
        .filter(|item| matches!(&item.body, Body::Message { text, .. } if text == says))
        .collect();
    assert_eq!(told.len(), 1, "{:?}", texts(&view));
    assert_eq!(told[0].author, world.person());
    // Its App's words say what came of the answer: no Question stands for them.
    assert!(answers_told(&view).is_empty());
    assert!(!texts(&view).contains(&"message: too early".to_owned()));
    // No Harness waited for the answer, so none failed to get it: the
    // Question keeps its answer.
    let kept = view.items.iter().find(|item| item.id == ask).unwrap();
    assert!(matches!(
        &kept.body,
        Body::Question { state: QuestionState::Answered, answer: Some(a), .. } if a == "once"
    ));
    assert!(world.events_of(&thread, "question.closed").await.is_empty());
}
