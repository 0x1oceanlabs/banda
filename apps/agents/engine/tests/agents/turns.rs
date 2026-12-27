use super::*;

#[tokio::test]
async fn a_question_waits_for_a_person_and_offers_every_answer_of_the_harness() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let view = world
        .until(&sent["task"], |v| {
            v.items.iter().any(|i| {
                matches!(
                    i.body,
                    Body::Question {
                        state: QuestionState::Open,
                        ..
                    }
                )
            })
        })
        .await;
    let question = view.items.last().unwrap();
    let Body::Question { title, choices, .. } = &question.body else {
        panic!("a Question")
    };
    assert_eq!(title, "Run a check");
    let ids: Vec<_> = choices.iter().map(|c| (c.id.as_str(), c.always)).collect();
    assert_eq!(ids, [("allow", false), ("always", true), ("reject", false)]);

    let by_agent = world
        .call(
            world.agent(),
            "agents.answer",
            json!({ "item": question.id, "choice": "allow" }),
        )
        .await;
    assert_eq!(by_agent.unwrap_err().code, Code::Forbidden);
    let unknown = world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question.id, "choice": "maybe" }),
        )
        .await;
    assert_eq!(unknown.unwrap_err().code, Code::Invalid);
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question.id, "choice": "always" }),
        )
        .await
        .unwrap();

    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(
        texts(&view),
        [
            "message: please ask first",
            "tool: Run a check (Done)",
            "question: Run a check (Answered)",
            "message: The check passed.",
        ]
    );
}

#[tokio::test]
async fn the_list_says_where_each_threads_work_stands() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let view = world.until(&sent["task"], asking).await;
    let (question, _) = open(&view).unwrap();
    let turn = serde_json::from_value(sent["turn"].clone()).unwrap();
    let listed = world.threads().await.threads.remove(0);
    let latest = listed.latest.clone().unwrap();
    assert_eq!((latest.turn, latest.state), (turn, TurnState::Running));
    assert!(latest.began > 0, "it says when it began");
    assert_eq!(listed.message.as_deref(), Some("please ask first"));
    let asking: Vec<_> = listed.asking.iter().map(|a| a.item).collect();
    assert_eq!(asking, [question], "it waits for its Person");
    assert!(!listed.asking[0].title.is_empty(), "and says what it asks");

    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let listed = world.threads().await.threads.remove(0);
    assert_eq!(listed.latest.map(|l| l.state), Some(TurnState::Done));
    assert!(listed.asking.is_empty(), "the answer was all it asked");
}

/// Each turn that runs counts in the engine's count of what is at work,
/// which keeps the machine awake: one that waits for a message, and one
/// that waits on its Person's Question, until each ends (ADR 0097,
/// decision 1).
#[tokio::test]
async fn a_turn_counts_as_at_work_while_it_waits_on_its_person_until_it_ends() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    let mut count = working.count();
    let agents = Agents::new(harnesses()).counted_in(working);
    let world = World::new_with(root.path(), agents).await;
    assert_eq!(*count.borrow_and_update(), 0);

    let waits = world.send(None, "wait").await;
    world
        .until(&waits["task"], |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let asks = world.send(None, "please ask first").await;
    let view = world.until(&asks["task"], asking).await;
    let (question, _) = open(&view).unwrap();
    assert_eq!(*count.borrow_and_update(), 2, "both run, waiting");

    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    let at_most = |n: usize| {
        let mut count = count.clone();
        async move {
            let counted = count.wait_for(|count| *count <= n);
            tokio::time::timeout(Duration::from_secs(10), counted)
                .await
                .expect("the count falls")
                .map(|count| *count)
                .unwrap()
        }
    };
    assert_eq!(at_most(1).await, 1, "the answered turn ended");
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": waits["turn"] }),
        )
        .await
        .unwrap();
    assert_eq!(at_most(0).await, 0, "the stopped one too");
    let view = world.thread(&asks["task"]).await;
    assert_eq!(state(&view, &asks["turn"]), Some(TurnState::Done));
}

#[tokio::test]
async fn a_turn_its_harness_cancels_unasked_fails_rather_than_stops() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "quit now").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Failed)
        })
        .await;
    assert_eq!(
        view.turns[0].reason.as_deref(),
        Some("The Agent's program ended the turn by itself.")
    );
}

/// A Harness that ends its turn as its plan was not approved, as Claude
/// Code's adapter does on "No, keep planning", ended it on its Person's
/// answer: a quiet stop in Banda's words, with nothing to try again, and
/// its Task does not stand failed. What waits goes on, as its Person's
/// next word (#4744).
#[tokio::test]
async fn a_turn_its_harness_ends_as_its_plan_was_not_approved_stops() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "propose a plan").await;
    let thread = &sent["task"];
    let view = world.until(thread, asking).await;
    let (item, _) = open(&view).unwrap();
    world.answer(item, "plan").await;
    let view = world.ended(&sent).await;
    let turn = &view.turns[0];
    assert_eq!(turn.state, TurnState::Stopped);
    assert_eq!(
        turn.reason.as_deref(),
        Some("The plan was not approved. Tell the Agent what to change.")
    );
    assert_eq!(turn.failure, None);
    assert!(!turn.can.retry);
    let stands = stands_said(&world, thread).await;
    assert_ne!(stands["calls"], "failed", "{stands}");

    let again = world.send(Some(thread), "propose a plan").await;
    let view = world.until(thread, asking).await;
    let waits = world.send(Some(thread), "second").await;
    world.answer(open(&view).unwrap().0, "plan").await;
    let view = world.ended(&waits).await;
    assert_eq!(state(&view, &again["turn"]), Some(TurnState::Stopped));
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Done));
}

/// An Agent that went on after its plan was not approved, and whose
/// Harness then cancels the turn, failed it: no one stopped that work.
#[tokio::test]
async fn a_cancel_after_the_agent_went_on_from_a_declined_plan_fails() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "propose a plan and go on").await;
    let view = world.until(&sent["task"], asking).await;
    world.answer(open(&view).unwrap().0, "plan").await;
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
}

/// A Person's Stop always ends (ADR 0109, decision 4): a Harness that
/// does not end a stopped turn is no longer waited for once the grace
/// passed. The turn ends as stopped with what it said, its end says why,
/// and the Task takes its next message in a new process.
#[tokio::test]
async fn a_stop_its_harness_never_answers_ends_after_the_grace() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).stop_ends_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let (task, view) = world.finish(None, "which session").await;
    let before = last_reply(&view);
    stop_unhearing(&world, &task, || async {}).await;

    let after = world.finish(Some(&task), "which session").await.1;
    assert_ne!(process(&last_reply(&after)), process(&before), "{before}");
}

/// A process another Task's turn works in is kept, as a stopped turn its
/// Harness did not end is let go there: that turn ends as its own, and
/// the stopped Task's next message runs in the same process.
#[tokio::test]
async fn a_stop_never_answered_keeps_the_process_another_task_works_in() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).stop_ends_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let (task, view) = world.finish(None, "which session").await;
    let before = last_reply(&view);
    let other = std::cell::OnceCell::new();
    stop_unhearing(&world, &task, || async {
        let slow = world.send(None, "slow please").await;
        world
            .until(&slow["task"], |v| {
                state(v, &slow["turn"]) == Some(TurnState::Running)
            })
            .await;
        other.set(slow).unwrap();
    })
    .await;

    let other = other.get().unwrap();
    world
        .until(&other["task"], |v| {
            state(v, &other["turn"]) == Some(TurnState::Done)
        })
        .await;
    let after = world.finish(Some(&task), "which session").await.1;
    assert_eq!(process(&last_reply(&after)), process(&before), "{before}");
}

/// Sends `unhearing` into `task`, does `meanwhile` once it works, stops it, and
/// sees it end as stopped with what it said, and its end say why.
async fn stop_unhearing<F: Future<Output = ()>>(
    world: &World,
    task: &Value,
    meanwhile: impl FnOnce() -> F,
) {
    let unhearing = world.send(Some(task), "unhearing please").await;
    world
        .until(task, |v| texts(v).iter().any(|t| t == "message: working "))
        .await;
    meanwhile().await;
    let stop = json!({ "turn": unhearing["turn"] });
    world
        .call(world.person(), "agents.stop", stop)
        .await
        .unwrap();
    let view = world
        .until(task, |v| {
            state(v, &unhearing["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    assert!(
        texts(&view).contains(&"message: working ".to_owned()),
        "it kept what it said"
    );
    let ended = (view.turns.iter()).find(|turn| json!(turn.id) == unhearing["turn"]);
    let said = ended.unwrap().reason.as_deref().unwrap_or_default();
    assert!(said.starts_with("The Agent did not stop in time"), "{said}");
}

#[tokio::test]
async fn turns_wait_in_order_and_stop_before_or_while_they_run() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.send(None, "slow please").await;
    let waiting = world.send(Some(&slow["task"]), "hello").await;
    let view = world
        .until(&slow["task"], |v| {
            state(v, &slow["turn"]) == Some(TurnState::Running)
        })
        .await;
    assert_eq!(state(&view, &waiting["turn"]), Some(TurnState::Queued));

    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": waiting["turn"] }),
        )
        .await
        .unwrap();
    let view = world.thread(&slow["task"]).await;
    assert_eq!(
        state(&view, &waiting["turn"]),
        Some(TurnState::Stopped),
        "a waiting turn stops at once"
    );

    world
        .until(&slow["task"], |v| {
            texts(v).iter().any(|t| t.starts_with("message: 0 "))
        })
        .await;
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": slow["turn"] }),
        )
        .await
        .unwrap();
    let view = world
        .until(&slow["task"], |v| {
            state(v, &slow["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    let replies = texts(&view);
    assert!(
        replies.iter().all(|t| !t.contains("You said")),
        "the stopped turn never ran: {replies:?}"
    );
}

#[tokio::test]
async fn a_harness_that_dies_fails_its_turn_and_the_next_turn_starts_it_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let crash = world.send(None, "crash now").await;
    let view = world
        .until(&crash["task"], |v| {
            state(v, &crash["turn"]) == Some(TurnState::Failed)
        })
        .await;
    assert_eq!(view.turns[0].failure, Some(Failure::HarnessStopped));
    assert_eq!(
        view.turns[0].reason.as_deref(),
        Some("Fake stopped while it worked.")
    );

    let again = world.send(Some(&crash["task"]), "hello again").await;
    let view = world
        .until(&crash["task"], |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(
        texts(&view).last().unwrap(),
        "message: You said: hello again"
    );
}

#[test]
fn a_thread_on_a_harness_this_computer_lacks_fails_plainly() {
    let root = tempfile::tempdir().unwrap();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project, thread) = first.block_on(async {
        let world = World::new(root.path()).await;
        let params = json!({ "harness": "elsewhere", "text": "hello" });
        let refused = world
            .call(world.person(), "agents.send", params)
            .await
            .unwrap_err();
        assert_eq!(
            refused.message,
            "This computer has no Agent named \"elsewhere\"."
        );
        let (thread, _) = world.finish(None, "hello").await;
        (world.owner, world.project, thread)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    runtime().block_on(async {
        // The machine's list lost the Harness the Thread started on.
        let none = Agents::new(Harnesses::new(Vec::new()));
        let kernel = World::open_with(root.path(), owner, none).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".to_owned(),
        };
        let sent = world.send(Some(&thread), "again").await;
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Failed)
            })
            .await;
        assert_eq!(
            view.turns[1].reason.as_deref(),
            Some("This computer has no Agent named \"fake\".")
        );
    });
}

#[test]
fn a_restart_closes_the_question_of_the_turn_it_cut_and_goes_on_with_it() {
    let root = tempfile::tempdir().unwrap();
    let runtime = || tokio::runtime::Runtime::new().unwrap();

    let before = runtime();
    let (owner, project, thread, turn) = before.block_on(async {
        let world = World::new(root.path()).await;
        let sent = world.send(None, "ask before you check").await;
        world
            .until(&sent["task"], |v| {
                v.items
                    .iter()
                    .any(|i| matches!(i.body, Body::Question { .. }))
            })
            .await;
        (
            world.owner,
            world.project,
            sent["task"].clone(),
            sent["turn"].clone(),
        )
    });
    // The engine stops: its tasks end and the Harness's process goes.
    before.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());

    runtime().block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let view = kernel
            .call(
                Participant::Person(owner),
                "agents.task",
                Some(project),
                None,
                json!({ "thread": thread }),
            )
            .await
            .unwrap();
        let view: ThreadView = serde_json::from_value(view).unwrap();
        // It waits to go on, first, or does, once the engine's outbox started
        // it.
        let now = state(&view, &turn).unwrap();
        assert!(
            matches!(now, TurnState::Queued | TurnState::Running),
            "{now:?}"
        );
        let asked = view.items.iter().find_map(|item| match &item.body {
            Body::Question { state, .. } => Some(*state),
            _ => None,
        });
        assert_eq!(asked, Some(QuestionState::Closed));
    });
}

#[tokio::test]
async fn a_failed_turn_says_what_kind_of_failure_it_was() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    for (text, failure, reason) in [
        (
            "sign in please",
            Failure::SignIn,
            "Fake needs you to sign in.",
        ),
        ("fail now", Failure::PROVIDER, "Fake reported an error."),
        (
            "quit now",
            Failure::PROVIDER,
            "The Agent's program ended the turn by itself.",
        ),
    ] {
        let (_, view) = failing(&world, text).await;
        assert_eq!(view.turns[0].failure, Some(failure), "{text}");
        assert_eq!(view.turns[0].reason.as_deref(), Some(reason), "{text}");
    }
}

/// A command its Harness refuses as asked fails in Banda's words, and is
/// not tried again by any door: it would be refused the same. Its Task
/// calls its Person as for a turn that ended, not one that broke (#4733).
#[tokio::test]
async fn a_command_its_harness_refuses_says_so_and_is_not_tried_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = failing(&world, "/clear and go on").await;
    let turn = &view.turns[0];
    assert_eq!(turn.failure, Some(Failure::REFUSED));
    assert_eq!(
        turn.reason.as_deref(),
        Some("Nothing was cleared: only /clear on its own, sent by you, does that.")
    );
    assert!(!turn.can.retry, "no Try again");
    let refused = world.on_turn("agents.retry", &sent["turn"]).await;
    assert!(refused.is_err(), "{refused:?}");
    // Its Person's command was declined: the Task broke nothing.
    world.stands_said(&sent["task"]).await;
    let stands = world.listed(&sent["task"]).await.stands.unwrap();
    assert_eq!(json!(stands.calls), "done", "{stands:?}");
}

/// While the engine drains before a restart, a message sent now waits
/// for it (ADR 0086, decision 6): the Task says `restarts`, by a fact
/// once a message waits, and the message's turn waits in the queue until
/// the drain ends; then it runs, and the Task says `starts` again.
#[tokio::test]
async fn a_message_sent_while_the_engine_drains_waits_for_the_restart() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    let agents = Agents::new(harnesses()).counted_in(working.clone());
    let world = World::new_with(root.path(), agents).await;
    let (thread, view) = world.finish(None, "hello").await;
    let thread = &thread;
    assert_eq!(view.now, Some(Now::Starts), "nothing drains yet");

    let before = world.events_of(thread, "thread.can").await;
    let drain = working.drain();
    world.until(thread, |v| v.now == Some(Now::Restarts)).await;
    let said = world.events_of(thread, "thread.can").await;
    assert_eq!(
        said.len(),
        before.len(),
        "a Task at rest is said as it moves"
    );

    let waits = world.send(Some(thread), "after the restart").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(thread).await;
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));
    assert_eq!(view.now, Some(Now::Restarts), "still, with one waiting");
    let said = world.events_of(thread, "thread.can").await;
    assert_eq!(said.last().unwrap()["now"], "restarts", "said by a fact");

    drop(drain);
    let view = world.ended(&waits).await;
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Done));
    let view = world.until(thread, |v| v.now == Some(Now::Starts)).await;
    assert_eq!(view.now, Some(Now::Starts));
}

/// Messages that wait as the engine drains run in the order they were sent
/// once it started again: the first, whose start the restart cut, is not
/// put behind the rest (#5450).
#[test]
fn messages_sent_while_the_engine_drains_run_in_their_order_after_the_restart() {
    const SENT: [&str; 3] = ["one", "two", "three"];
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()).counted_in(working.clone()),
        async |world| {
            let (thread, _) = world.finish(None, "hello").await;
            let drain = working.drain();
            for text in SENT {
                world.send(Some(&thread), text).await;
            }
            // The outbox takes up the first's start, which waits there.
            tokio::time::sleep(Duration::from_millis(300)).await;
            (thread, drain)
        },
        async |world, (thread, drain)| {
            drop(drain);
            let view = world.until(&thread, settled(4)).await;
            // A message reads where its turn started.
            let ran = view.items.iter().filter_map(|item| match &item.body {
                Body::Message { text, .. } => SENT.into_iter().find(|sent| sent == text),
                _ => None,
            });
            assert_eq!(ran.collect::<Vec<_>>(), SENT);
        },
    );
}

/// So does a turn tried again as the engine drains, which goes before what
/// waited behind the one that failed (#5450).
#[test]
fn a_turn_tried_again_while_the_engine_drains_goes_first_after_the_restart() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()).counted_in(working.clone()),
        async |world| {
            let wait = world.waiting(None).await;
            let thread = wait["task"].clone();
            let crash = world.send(Some(&thread), "crash").await;
            let after = world.send(Some(&thread), "after").await;
            world.steer(&thread, "go on").await;
            world.ended(&crash).await;
            let drain = working.drain();
            let again = world.on_turn("agents.retry", &crash["turn"]).await.unwrap();
            tokio::time::sleep(Duration::from_millis(300)).await;
            (after, again, drain)
        },
        async |world, (after, again, drain)| {
            drop(drain);
            let view = world.ended(&again).await;
            assert_eq!(state(&view, &again["turn"]), Some(TurnState::Failed));
            assert_eq!(state(&view, &after["turn"]), Some(TurnState::Queued));
            assert!(view.held, "its Harness stopped again");
        },
    );
}

/// A turn that began after one tried again is its Task's latest, though it
/// was sent before (#5456): the list says it works, its failure is the
/// Task's, and it may be tried again.
#[tokio::test]
async fn the_turn_behind_one_tried_again_is_the_latest_once_it_begins() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let crash = world.send(Some(&thread), "crash").await;
    let behind = world.send(Some(&thread), "crash").await;
    world.steer(&thread, "go on").await;
    world.ended(&crash).await;
    let again = world.on_turn("agents.retry", &crash["turn"]).await.unwrap();
    world.ended(&again).await;
    assert_eq!(latest(&world, &thread).await, again["turn"]);

    world.resumes(&thread).await;
    let view = world.ended(&behind).await;
    assert_eq!(state(&view, &behind["turn"]), Some(TurnState::Failed));
    assert_eq!(latest(&world, &thread).await, behind["turn"], "the list's");
    let again = world.on_turn("agents.retry", &behind["turn"]).await;
    assert_ne!(again.unwrap(), Value::Null, "its failure goes again");
}

#[tokio::test]
async fn a_failed_turn_can_be_tried_again_once_it_is_the_latest() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = failing(&world, "flaky one").await;
    let retry = |turn: &Value| {
        world.call(
            world.person(),
            "agents.retry",
            json!({ "turn": turn.clone() }),
        )
    };
    let again = retry(&sent["turn"]).await.unwrap();
    assert_eq!(again["item"], sent["item"], "the same message");
    let view = world
        .until(&sent["task"], |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
    assert_eq!(opened(root.path(), &sent["turn"]).0, "person");
    assert_eq!(opened(root.path(), &again["turn"]).0, "retry");
    assert_eq!(texts(&view).last().unwrap(), "message: You said: flaky one");
    assert_eq!(
        view.items
            .iter()
            .filter(|i| matches!(i.body, Body::Message { .. }) && i.turn.is_none())
            .count(),
        1,
        "the message is not posted twice"
    );

    let twice = retry(&sent["turn"]).await.unwrap();
    assert_eq!(twice, Value::Null, "it went again already: nothing to do");
    let refused = retry(&again["turn"]).await.unwrap_err();
    assert!(refused.message.contains("failed"), "{}", refused.message);

    // A failed turn with a later one after it, which ran another message.
    let thread = &sent["task"];
    let flaky = world.send(Some(thread), "flaky two").await;
    world
        .until(thread, |v| {
            state(v, &flaky["turn"]) == Some(TurnState::Failed)
        })
        .await;
    let later = world.send(Some(thread), "later").await;
    world
        .until(thread, |v| {
            state(v, &later["turn"]) == Some(TurnState::Done)
        })
        .await;
    let refused = retry(&flaky["turn"]).await.unwrap_err();
    assert!(refused.message.contains("latest"), "{}", refused.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_stopped_as_it_waited_is_not_its_tasks_latest_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, _) = world.finish(None, "hello").await;
    let slow = world.send(Some(&task), "slow please").await;
    let flaky = world.send(Some(&task), "flaky one").await;
    let behind = world.send(Some(&task), "behind it").await;
    let begun = |v: &ThreadView| state(v, &slow["turn"]) == Some(TurnState::Running);
    world.until(&task, begun).await;
    (world.on_turn("agents.stop", &behind["turn"]).await).unwrap();
    let latest = world.listed(&task).await.latest.unwrap();
    assert_eq!(json!(latest.turn), slow["turn"], "the one that runs");
    // What waited before it runs, and fails: it goes again.
    let view = world.ended(&flaky).await;
    assert_eq!(state(&view, &behind["turn"]), Some(TurnState::Stopped));
    let latest = world.listed(&task).await.latest.unwrap();
    assert_eq!(json!(latest.turn), flaky["turn"]);
    assert_eq!(latest.state, TurnState::Failed);
    let again = world.on_turn("agents.retry", &flaky["turn"]).await.unwrap();
    assert_eq!(again["item"], flaky["item"], "the same message");
}

/// A Person who marked a Task read as only one stopped as it waited had
/// ended sees the one that ran once that ends too.
#[tokio::test(flavor = "multi_thread")]
async fn a_turn_that_ran_is_seen_after_one_stopped_as_it_waited() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.waiting(None).await;
    let task = &slow["task"];
    let behind = world.send(Some(task), "behind it").await;
    (world.on_turn("agents.stop", &behind["turn"]).await).unwrap();
    let person = world.person();
    world.read(person, task, None).await.unwrap();
    let seen = async || json!(world.listed(task).await.seen);
    assert_eq!(seen().await, behind["turn"], "the one that ended");
    world.on_turn("agents.stop", &slow["turn"]).await.unwrap();
    world.ended(&slow).await;
    make_arc(&world, task, None).await;
    let unread = async || world.listed(task).await.unread;
    assert!(unread().await > 0, "what it wrote in the one that ran");
    world.read(person, task, None).await.unwrap();
    assert_eq!(seen().await, slow["turn"]);
    assert_eq!(unread().await, 0);
    world
        .read(person, task, Some(&behind["turn"]))
        .await
        .unwrap();
    assert_eq!(
        seen().await,
        slow["turn"],
        "it goes back to none that never ran"
    );
}
