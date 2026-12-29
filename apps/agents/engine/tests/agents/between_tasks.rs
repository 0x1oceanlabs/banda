use super::*;

#[tokio::test]
async fn an_agent_writes_to_another_thread_and_its_answer_comes_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, asking) = world.finish(None, "hello").await;
    let (b, answering) = world.finish(None, "hi there").await;
    let sent = world
        .write(agent_of(&asking), Some(&b), "count the files")
        .await
        .unwrap();
    assert_eq!(opened(root.path(), &sent["turn"]), by("asked", &a));

    // B keeps the plain words, by A's Agent; its Harness read who wrote.
    let view = world.until(&b, settled(2)).await;
    let message = view.items.iter().find(|i| json!(i.id) == sent["item"]);
    assert_eq!(message.unwrap().author, agent_of(&asking));
    let said = texts(&view);
    assert_eq!(said[3], "message: count the files");
    // The Person's turn is theirs to go back to, the one A's Agent asked
    // for is not (#2285).
    let by_person: Vec<bool> = view.turns.iter().map(|turn| turn.by_person).collect();
    assert_eq!(by_person, [true, false]);
    // It asks: neither the item nor its fact says it answers.
    let asks = matches!(message.unwrap().body, Body::Message { answers: false, .. });
    assert!(asks);
    assert_eq!(world.posted_answers(&b).await, [Value::Null, Value::Null]);
    let from = format!(
        "message: You said: The Agent of Task \"hello\" ({}), another Agent of this Project",
        a.as_str().unwrap()
    );
    assert!(said[5].starts_with(&from), "{}", said[5]);
    assert!(said[5].ends_with("\n\ncount the files"), "{}", said[5]);

    // B's last reply goes back to A by itself, from B's Agent, and A goes on.
    let view = world.until(&a, settled(2)).await;
    let answered = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &answered), by("answered", &b));
    let answer = view.items.iter().find(|i| i.id == view.turns[1].message);
    assert_eq!(answer.unwrap().author, agent_of(&answering));
    let answers = matches!(answer.unwrap().body, Body::Message { answers: true, .. });
    assert!(answers, "the item says it answers");
    assert_eq!(world.posted_answers(&a).await, [Value::Null, json!(true)]);
    let said_in_a = texts(&view);
    assert_eq!(said_in_a[3], said[5], "the answer is B's last reply");
    let from = format!(
        "message: You said: The Agent of Task \"hi there\" ({}), another Agent of this Project, answers",
        b.as_str().unwrap()
    );
    assert!(said_in_a[5].starts_with(&from), "{}", said_in_a[5]);
    // An answer is not asked again.
    assert_eq!(world.thread(&b).await.turns.len(), 2);

    // An Agent that reads B sees whose each message is (`agents.entries`):
    // its Person's, its own Agent's, and A's Agent's, which asked.
    let read = (world.call(world.agent(), "agents.entries", json!({ "thread": b })))
        .await
        .unwrap();
    let by_whom: Vec<&str> = (read["entries"].as_array().unwrap().iter())
        .filter(|entry| entry["body"]["kind"] == "message")
        .map(|entry| entry["by"].as_str().unwrap())
        .collect();
    assert_eq!(by_whom, ["person", "agent", "another_agent", "agent"]);
}

#[tokio::test]
async fn an_agent_starts_a_thread_on_a_harness_and_hears_from_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, view) = world.finish(None, "hello").await;
    let sent = world
        .write(agent_of(&view), None, "look around")
        .await
        .unwrap();
    let started = &sent["task"];
    assert_ne!(*started, a);
    assert_eq!(opened(root.path(), &sent["turn"]), by("asked", &a));
    let view = world.until(started, settled(1)).await;
    assert_eq!(view.thread.title, "look around");
    let view = world.until(&a, settled(2)).await;
    let answered = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &answered), by("answered", started));
    assert_eq!(world.threads().await.threads.len(), 2);
}

#[tokio::test]
async fn a_thread_an_agent_started_is_the_child_of_the_agents_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // Its Agent names its reply, which a fork goes to.
    let (a, view) = world.finish(None, "remember apples").await;
    let agent = agent_of(&view);
    // The Person's own Thread is no one's child, and a fork is none's,
    // even one an Agent made. It forks first: once its child answers, the
    // Thread works again and is not forked.
    let turn = json!({ "turn": view.turns[0].id });
    let forked = world.call(agent, "agents.fork", turn).await.unwrap();
    for none in [&a, &forked["thread"]] {
        assert_eq!(world.listed(none).await.parent, None);
        let started = world.events_of(none, "thread.started").await;
        assert_eq!(started[0].get("parent"), None);
    }

    let sent = world.write(agent, None, "look around").await.unwrap();
    let child = &sent["task"];
    // The list says it, and so does the fact a window's list follows.
    let parent = world.listed(child).await.parent;
    assert_eq!(parent.map(|parent| json!(parent)), Some(a.clone()));
    let started = world.events_of(child, "thread.started").await;
    assert_eq!(started[0]["parent"], a);
    // Its answer comes back as any child's does.
    world.until(&a, settled(2)).await;
}

#[tokio::test]
async fn a_child_whose_parent_was_deleted_still_names_it_and_lists() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, view) = world.finish(None, "remember apples").await;
    let sent = world.write(agent_of(&view), None, "look around").await;
    let child = &sent.unwrap()["task"];
    world.until(&a, settled(2)).await;
    let person = world.person();
    world.archive(person, &a, true).await.unwrap();
    world.delete(person, &a).await.unwrap();

    // The child keeps its parent's id, a Thread no list has now, and the
    // list reads as before (ADR 0098, decisions 14 and 24).
    let threads = world.threads().await.threads;
    assert_eq!(threads.len(), 1);
    assert_eq!(json!(threads[0].thread.id), *child);
    assert_eq!(threads[0].parent.map(|parent| json!(parent)), Some(a));
}

#[tokio::test]
async fn a_failed_turn_an_agent_asked_for_answers_again_when_tried_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, asking) = world.finish(None, "hello").await;
    let (b, _) = world.finish(None, "hi there").await;
    let sent = world
        .write(agent_of(&asking), Some(&b), "flaky count")
        .await
        .unwrap();
    world.until(&b, settled(2)).await;
    let view = world.until(&a, settled(2)).await;
    assert!(texts(&view)[3].starts_with("message: Its turn ended failed: "));

    let params = json!({ "turn": sent["turn"] });
    let again = world
        .call(world.person(), "agents.retry", params)
        .await
        .unwrap();
    assert_eq!(opened(root.path(), &again["turn"]), by("retry", &a));
    // And its answer is of the same entry.
    let entry = |turn: &Value| {
        let entry = "SELECT item FROM agents_sent WHERE turn = ?1";
        let turn = [turn.as_str().unwrap()];
        store_of(root.path()).query_row(entry, turn, |row| row.get::<_, String>(0))
    };
    let shown = entry(&sent["turn"]).unwrap();
    assert_eq!(entry(&again["turn"]).unwrap(), shown);
    let tried = world.until(&b, settled(3)).await;
    let view = world.until(&a, settled(3)).await;
    let reply = texts(&tried).pop().unwrap();
    assert!(
        texts(&view).contains(&reply),
        "the reply went back: {reply}"
    );
}

#[tokio::test]
async fn an_agent_writes_neither_to_its_own_thread_nor_in_a_circle() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, va) = world.finish(None, "hello").await;
    let (b, vb) = world.finish(None, "hi there").await;
    let (c, vc) = world.finish(None, "good day").await;
    let (agent_a, agent_b, agent_c) = (agent_of(&va), agent_of(&vb), agent_of(&vc));
    let code = |written: Result<Value, banda_kernel::Refusal>| written.unwrap_err().code;
    let own = world.write(agent_a, Some(&a), "hello me").await;
    assert_eq!(code(own), Code::Invalid);

    // A asks B, and B asks C, while each one's turn goes on.
    world.write(agent_a, Some(&b), "slow count").await.unwrap();
    let circle = world.write(agent_b, Some(&a), "answer").await;
    assert_eq!(code(circle), Code::Conflict);
    world.write(agent_b, Some(&c), "slow too").await.unwrap();
    for to in [&a, &b] {
        let circle = world.write(agent_c, Some(to), "answer").await;
        assert_eq!(code(circle), Code::Conflict);
    }

    // Once the answers came back, nobody waits.
    world.until(&b, settled(3)).await;
    world.until(&a, settled(2)).await;
    world.write(agent_c, Some(&a), "now then").await.unwrap();
    // An Agent of no Thread writes nowhere.
    let nowhere = world.write(world.agent(), Some(&a), "hi").await;
    assert_eq!(code(nowhere), Code::Forbidden);
}

#[tokio::test]
async fn an_agent_writes_neither_over_a_persons_question_nor_into_another_project() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let sent = world.send(None, "please ask first").await;
    world.until(&sent["task"], asking).await;
    let refused = world.write(agent, Some(&sent["task"]), "yes, go on").await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);

    // A pass keeps its Agent in its own Project, whatever it calls.
    let walled = Caller {
        only: Some(ProjectId::new()),
        ..Caller::from(agent)
    };
    let params = json!({ "harness": "fake", "text": "elsewhere" });
    let command = Some(CommandId::new());
    let refused = world
        .kernel
        .call(walled, "agents.send", Some(world.project), command, params)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
}

#[tokio::test]
async fn an_agent_finds_the_tasks_of_its_persons_other_projects() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // This Project's alone, as before, whatever it is sent.
    for params in [
        Value::Null,
        json!({}),
        json!({ "scope": null }),
        json!({ "scope": "project" }),
    ] {
        let listed = work.call(agent_a, "agents.tasks", params).await.unwrap();
        assert_eq!(listed["tasks"][0]["id"], a);
        assert!(listed.get("elsewhere").is_none(), "{listed}");
    }
    // In few words: this Project's as cards, and no more than asked.
    let short = json!({ "short": true });
    let listed = work.call(agent_a, "agents.tasks", short).await.unwrap();
    assert_eq!(listed["tasks"], json!([]), "{listed}");
    assert_eq!(listed["cards"][0]["task"], a);
    assert_eq!(listed["cards"][0]["project"], json!(work.project));
    let none = json!({ "limit": 0, "scope": "person" });
    let listed = work.call(agent_a, "agents.tasks", none).await.unwrap();
    assert_eq!(listed["tasks"], json!([]), "{listed}");
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    // The Person's: Home's Task as a card, and not this Project's again.
    let scope = json!({ "scope": "person" });
    let listed = work.call(agent_a, "agents.tasks", scope).await.unwrap();
    assert_eq!(listed["tasks"][0]["id"], a);
    assert!(listed.get("withheld").is_none(), "{listed}");
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    assert_eq!(cards[0]["task"], b);
    assert_eq!(cards[0]["project"], json!(home.project));
    assert_eq!(cards[0]["project_name"], "Home");
    assert_eq!(cards[0]["harness"], "fake");
    // As the bar counts it: it finished, and its Person has not seen it.
    assert_eq!(
        whatever_since(&cards[0]["stands"]),
        json!({ "stand": "turn", "calls": "done" })
    );
    // The card is how it finds the Task it asks.
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_a, "agents.send", ask).await.unwrap();
    // A Project its Person has not trusted is told of no other's Tasks.
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let scope = json!({ "scope": "person" });
    let listed = work.call(agent_a, "agents.tasks", scope).await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    // And is told it may not look, not that nothing waits.
    assert_eq!(listed["withheld"], true, "{listed}");
    let waits = json!({ "scope": "person", "waits": true });
    let listed = work.call(agent_a, "agents.tasks", waits).await.unwrap();
    assert_eq!(listed["withheld"], true, "{listed}");
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // In its own Project alone it asked for nothing more, and is told none.
    let own = work.call(agent_a, "agents.tasks", json!({})).await.unwrap();
    assert!(own.get("withheld").is_none(), "{own}");
}

/// A Project whose Person takes no word from another by name, or holds
/// its words, shows that one none of its Tasks either, as it lets it
/// watch none (#3518): its cards are not given, to the Agent nor the
/// Person there, and under `waits` the list says this machine answered
/// only in part. With the word taken back, they are.
#[tokio::test]
async fn a_project_that_takes_no_word_from_another_shows_it_no_cards() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (_, agent_a) = work.at_work().await;
    let says = |says: Value| {
        let said = json!({ "project": work.project, "says": says });
        home.call(home.person(), "agents.set_inbound", said)
    };
    let cards = |by: Participant, params: Value| {
        let listed = work.call(by, "agents.tasks", params);
        async move {
            let listed = listed.await.unwrap();
            let elsewhere = listed["elsewhere"].as_array().cloned().unwrap_or_default();
            let tasks: Vec<_> = elsewhere.iter().map(|card| card["task"].clone()).collect();
            (tasks, listed["partly"].clone())
        }
    };
    let (scope, waits) = (
        json!({ "scope": "person" }),
        json!({ "scope": "person", "waits": true }),
    );
    let only_b = std::slice::from_ref(&b);
    assert_eq!(cards(agent_a, scope.clone()).await.0, only_b);

    for word in ["refuse", "hold"] {
        says(json!(word)).await.unwrap();
        let (tasks, partly) = cards(agent_a, scope.clone()).await;
        assert!(tasks.is_empty(), "{word}: {tasks:?}");
        assert_eq!(partly, Value::Null, "{word}: the latest claim no whole");
        let (tasks, partly) = cards(agent_a, waits.clone()).await;
        assert!(tasks.is_empty(), "{word}: {tasks:?}");
        assert_eq!(partly, json!(["this machine"]), "{word}");
        let person = cards(work.person(), scope.clone()).await;
        assert!(person.0.is_empty(), "{word}: {person:?}");
    }
    says(json!("accept")).await.unwrap();
    assert_eq!(
        cards(agent_a, waits.clone()).await,
        (vec![b.clone()], Value::Null)
    );
    says(Value::Null).await.unwrap();
    assert_eq!(cards(agent_a, scope.clone()).await.0, only_b);

    // And none comes in of a Project this one takes no word from by name.
    let refuse = json!({ "project": home.project, "says": "refuse" });
    (work.call(work.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    let (tasks, partly) = cards(agent_a, waits).await;
    assert!(tasks.is_empty(), "{tasks:?}");
    assert_eq!(partly, Value::Null, "its Person's word, not a gap");
    assert!(
        cards(work.person(), scope).await.0.is_empty(),
        "nor to its Person"
    );
}

/// A Project of its Person's with no Task yet is found by `tasks` with
/// `scope: person`, in `empty`, by its ID and name (#4670), as its cards
/// would be (ADR 0166, decision 4): not asked what waits, where no card
/// says no Task; not where either Project takes no word from the other
/// by name; not by an Agent of a Project not trusted; and no more once
/// it has a Task, whose card it has.
#[tokio::test]
async fn an_agent_finds_its_persons_projects_with_no_task_yet() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (_, agent_a) = work.at_work().await;
    let listed = async |params: Value| work.call(agent_a, "agents.tasks", params).await.unwrap();
    let scope = json!({ "scope": "person" });
    let listed_home = json!([{ "project": home.project, "project_name": "Home" }]);
    assert_eq!(listed(scope.clone()).await["empty"], listed_home);
    let waits = listed(json!({ "scope": "person", "waits": true })).await;
    assert!(waits.get("empty").is_none(), "{waits}");

    for (at, of) in [(&home, work.project), (&work, home.project)] {
        let says = |says: Value| {
            let said = json!({ "project": of, "says": says });
            at.call(at.person(), "agents.set_inbound", said)
        };
        says(json!("refuse")).await.unwrap();
        let shut = listed(scope.clone()).await;
        assert!(shut.get("empty").is_none(), "{shut}");
        says(Value::Null).await.unwrap();
    }
    assert_eq!(listed(scope.clone()).await["empty"], listed_home);

    let trust = |trusted: bool| {
        let trust = json!({ "project": work.project, "trusted": trusted });
        work.call_in(None, work.person(), "projects.trust", trust)
    };
    trust(false).await.unwrap();
    let withheld = listed(scope.clone()).await;
    assert!(withheld.get("empty").is_none(), "{withheld}");
    trust(true).await.unwrap();

    let (b, _) = home.finish(None, "hi there").await;
    let found = listed(scope).await;
    assert!(found.get("empty").is_none(), "{found}");
    assert_eq!(found["elsewhere"][0]["task"], b);
}

/// One who leads reads where the Tasks it started stand, with no report
/// from them (#3447): a card says its Plan's now, next and what it needs,
/// what it waits on and who started it, and `tasks` answers for one Task
/// or for those the asker started, before any count cuts.
#[tokio::test]
async fn a_card_says_its_plans_standing_and_tasks_answers_for_those_one_started() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let lead = agent_of(&va);
    // The lead starts one; another Task here and Home's are their Person's.
    let sent = work.write(lead, None, "look around").await.unwrap();
    let here = sent["task"].clone();
    work.until(&here, settled(1)).await;
    work.until(&a, settled(2)).await;
    // Its own Agent, not the lead, whose message is its first entry.
    let its = Participant::Agent(work.listed(&here).await.agent);
    let (other, _) = work.finish(None, "good day").await;
    let (far, _) = home.finish(None, "hi there").await;

    // The started Task keeps its Plan and waits on a pull request.
    let steps = json!([
        { "text": "Write the note", "state": "done" },
        { "text": "Ask the ground lead", "state": "pending" },
        { "text": "Build the engine", "state": "in_progress" },
        { "text": "Show the pictures", "state": "waits", "needs": "Look at the two pictures" },
        { "text": "Open the PR", "state": "pending" },
        { "text": "Try it on devbox", "state": "pending" },
    ]);
    let plan = json!({ "steps": steps });
    work.call(its, "agents.plan", plan).await.unwrap();
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({ "subject": pull, "thread": here, "waits": true, "label": "#7" });
    work.call(work.person(), "pulls.say", wait).await.unwrap();
    // The Tasks hear it of the App in a change of their own.
    work.until_waits(&here, 1).await;

    // Those it started, and no other: the card says the Plan's standing.
    let started = json!({ "started": true });
    let listed = work.call(lead, "agents.tasks", started.clone());
    let listed = listed.await.unwrap();
    assert_eq!(listed["tasks"], json!([]), "{listed}");
    let cards = listed["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    let card = &cards[0];
    assert_eq!(card["task"], here);
    assert_eq!(card["parent"], a);
    assert_eq!(card["now"], "Build the engine");
    assert_eq!(card["next"], "Open the PR");
    assert_eq!(card["needs"], "Look at the two pictures");
    assert_eq!(card["plan"], "Show the pictures");
    assert_eq!(card["waits_on"], json!(["#7"]));
    assert!(card.get("quiet").is_none(), "{card}");
    // Its App says how that stands: the card has it, and no turn opens.
    let turns = work.listed(&here).await.latest.map(|turn| turn.turn);
    let stands = "checks ended, 1 red (waits/not waiting for Roma)";
    let say = json!({ "subject": pull, "stands": stands });
    work.call(work.person(), "pulls.say", say).await.unwrap();
    let line = json!([format!("#7: {stands}")]);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let listed = work.call(lead, "agents.tasks", started.clone());
        let listed = listed.await.unwrap();
        if listed["cards"][0]["waits_on"] == line {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{listed}");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let latest = work.listed(&here).await.latest.map(|turn| turn.turn);
    assert_eq!(latest, turns, "no turn for how it stands");
    // One it did not start says no parent, and nothing it does not have.
    let one = json!({ "short": true, "task": other });
    let listed = work.call(lead, "agents.tasks", one).await.unwrap();
    let cards = listed["cards"].as_array().unwrap();
    assert_eq!((cards.len(), &cards[0]["task"]), (1, &other), "{listed}");
    for none in ["parent", "now", "next", "needs", "waits_on"] {
        assert!(cards[0].get(none).is_none(), "{none}: {listed}");
    }
    // One Task of another Project, by its ID, with the Person's scope.
    let one = json!({ "short": true, "task": far, "scope": "person" });
    let listed = work.call(lead, "agents.tasks", one).await.unwrap();
    assert!(listed.get("cards").is_none(), "{listed}");
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!((cards.len(), &cards[0]["task"]), (1, &far), "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // Named, it is found behind the latest fifty.
    for n in 0..50 {
        work.finish(None, &format!("task {n}")).await;
    }
    let short = work.call(lead, "agents.tasks", json!({ "short": true }));
    let latest = short.await.unwrap();
    let ids: Vec<_> = (latest["cards"].as_array().unwrap().iter())
        .map(|card| card["task"].clone())
        .collect();
    assert!(!ids.contains(&here), "it is behind the cut");
    let listed = work.call(lead, "agents.tasks", started.clone());
    let listed = listed.await.unwrap();
    assert_eq!(listed["cards"][0]["task"], here, "{listed}");

    // Alone, `task` is the row of the whole list, as a window reads it.
    let row = work.call(lead, "agents.tasks", json!({ "task": here }));
    assert_eq!(row.await.unwrap()["tasks"][0]["id"], here);
    // One of the two, and what waits of those it started says it sorted
    // them out by name.
    let both = json!({ "task": here, "started": true });
    let both = work.call(lead, "agents.tasks", both).await.unwrap_err();
    assert_eq!(both.code, Code::Invalid);
    let waits = json!({ "started": true, "waits": true, "scope": "person" });
    let listed = work.call(lead, "agents.tasks", waits).await.unwrap();
    assert_eq!(listed["cards"][0]["task"], here, "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // A Person started none through Banda: `started` is an Agent's.
    let person = work.call(work.person(), "agents.tasks", started);
    assert_eq!(person.await.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn an_agent_asks_a_task_of_another_project_and_its_answer_comes_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, vb) = home.finish(None, "hi there").await;
    let (c, vc) = work.finish(None, "good day").await;
    let (agent_a, agent_b, agent_c) = (agent_of(&va), agent_of(&vb), agent_of(&vc));
    let to = |thread: &Value, project: ProjectId, text: &str| json!({ "thread": thread, "project": project, "text": text });
    let code = |written: Result<Value, banda_kernel::Refusal>| written.unwrap_err().code;

    // Words only, into a Task there is: only an Arc starts one there.
    let new = json!({ "harness": "fake", "project": home.project, "text": "count" });
    assert_eq!(
        code(work.call(agent_a, "agents.send", new).await),
        Code::Forbidden
    );

    // A asks B, of Home, while its turn goes on: B asks A nothing back.
    let sent = work.call(agent_a, "agents.send", to(&b, home.project, "slow count"));
    let sent = sent.await.unwrap();
    assert_eq!(sent["task"], b);
    let circle = home.call(agent_b, "agents.send", to(&a, work.project, "answer"));
    assert_eq!(code(circle.await), Code::Conflict);
    // B asks C, of Work: C's Agent writes to A in its own Project, and the
    // circle closes no more than across Projects.
    let asked = home.call(agent_b, "agents.send", to(&c, work.project, "slow too"));
    asked.await.unwrap();
    let local = work.write(agent_c, Some(&a), "answer").await;
    assert_eq!(code(local), Code::Conflict);
    // B waits for C, which another Project asked: B goes nowhere meanwhile.
    let moved = home.move_to(home.person(), &b, work.project).await;
    assert_eq!(code(moved), Code::Conflict);
    work.until(&c, settled(2)).await;

    // B's answer comes back to A, once; C's to B.
    let view = home.until(&b, settled(3)).await;
    // What A asked says whose Task wrote it, as B's Project lists no such.
    let from = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    let from = from.expect("the message names the Task that wrote it");
    assert_eq!(
        (from.project, json!(from.thread)),
        (work.project, a.clone())
    );
    assert_eq!(from.title, "hello");
    // Of this machine, it names none.
    assert_eq!(from.machine, None);
    work.until(&a, settled(2)).await;
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(work.posted_answers(&a).await), 1);
    assert_eq!(answered(home.posted_answers(&b).await), 1);
    // Once it came back, nobody waits.
    home.call(agent_b, "agents.send", to(&a, work.project, "now then"))
        .await
        .unwrap();
}

#[tokio::test]
async fn an_agent_tells_a_task_and_no_reply_comes_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (c, _) = work.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |told: Result<Value, banda_kernel::Refusal>| told.unwrap_err().code;
    let tells = |view: &ThreadView| {
        let told = |item: &&Item| matches!(item.body, Body::Message { tells: true, .. });
        view.items.iter().filter(told).count()
    };

    // A Task of its own Project, then one of another: each reads it in a
    // turn of its own.
    let note = json!({ "task": c, "text": "the build is green" });
    let told = work.call(agent_a, "agents.tell", note.clone()).await;
    assert_eq!(told.unwrap()["task"], c);
    assert_eq!(tells(&work.until(&c, settled(2)).await), 1);
    let there = json!({ "task": b, "project": home.project, "text": "the build is green" });
    work.call(agent_a, "agents.tell", there).await.unwrap();
    assert_eq!(tells(&home.until(&b, settled(2)).await), 1);
    // No reply came back, and nothing held A meanwhile.
    assert_eq!(work.until(&a, settled(1)).await.turns.len(), 1);

    // Only an Agent tells, and not its own Task.
    let person = work.call(work.person(), "agents.tell", note.clone()).await;
    assert_eq!(code(person), Code::Invalid);
    let own = json!({ "task": a, "text": "note" });
    assert_eq!(
        code(work.call(agent_a, "agents.tell", own).await),
        Code::Invalid
    );
    // A hundred tells in a row with nothing else between, and no more.
    for _ in 1..100 {
        work.call(agent_a, "agents.tell", note.clone())
            .await
            .unwrap();
    }
    let more = work.call(agent_a, "agents.tell", note.clone()).await;
    assert_eq!(code(more), Code::Conflict);
    // Any other turn starts the count anew, as its Person's word does
    // from the moment it is sent, behind the hundred that wait.
    work.send(Some(&c), "go on").await;
    work.call(agent_a, "agents.tell", note).await.unwrap();
}

/// A quiet tell is a line in the Task it goes to (#3447): shown there at
/// once, read by its Agent before the next message it gets, and no turn,
/// so it counts toward no bound and a Task told a hundred times in a row
/// takes it still. To another Project it goes by the door a tell does.
#[tokio::test]
async fn a_quiet_tell_is_a_line_that_opens_no_turn_and_is_read_before_the_next_message() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (c, _) = work.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |told: Result<Value, banda_kernel::Refusal>| told.unwrap_err().code;
    let quiet = |task: &Value, text: &str| json!({ "task": task, "text": text, "quiet": true });
    let id = a.as_str().unwrap();
    let line = format!("Task \"hello\" ({id}) tells you: noted, the build is green");
    let far =
        format!("Task \"hello\" ({id}) of Project \"Work\" tells you: noted, the build is green");

    // A Task of its own Project: the line shows, and no turn opens.
    let note = quiet(&c, "noted, the build is green");
    let told = work.call(agent_a, "agents.tell", note.clone()).await;
    assert_eq!(told.unwrap(), json!({ "task": c }));
    let view = work.until(&c, |view| !notices(view).is_empty()).await;
    assert_eq!(notices(&view), std::slice::from_ref(&line));
    assert_eq!(view.turns.len(), 1, "it opens no turn");
    // Its Agent reads it before the next message it gets, as no request.
    let (_, view) = work.finish(Some(&c), "go on").await;
    let said = last_reply(&view);
    assert!(
        said.starts_with("message: You said: Since your last turn, Banda told your Person this"),
        "{said}"
    );
    assert!(said.ends_with(&format!("\n- {line}\n\ngo on")), "{said}");

    // A Task of another Project, by the door a tell goes.
    let mut there = note.clone();
    there["task"] = b.clone();
    there["project"] = json!(home.project);
    let told = work.call(agent_a, "agents.tell", there.clone()).await;
    assert_eq!(told.unwrap()["task"], b);
    let view = home.until(&b, |view| !notices(view).is_empty()).await;
    assert_eq!(notices(&view), std::slice::from_ref(&far));
    assert_eq!(view.turns.len(), 1, "it opens no turn there");

    // Only an Agent, not its own Task, to a Task there is, in one line
    // of 299 characters, with no break of any kind.
    let person = work.call(work.person(), "agents.tell", note.clone()).await;
    assert_eq!(code(person), Code::Invalid);
    let own = work.call(agent_a, "agents.tell", quiet(&a, "noted")).await;
    assert_eq!(code(own), Code::Invalid);
    let none = quiet(&json!(uuid::Uuid::now_v7()), "noted");
    assert_eq!(
        code(work.call(agent_a, "agents.tell", none).await),
        Code::NotFound
    );
    for text in [
        "two\nlines",
        "two\rlines",
        "two\u{2028}lines",
        &"long".repeat(75),
    ] {
        let told = work.call(agent_a, "agents.tell", quiet(&c, text)).await;
        assert_eq!(code(told), Code::Invalid, "{text}");
    }

    // A hundred tells in a row, and no more: a quiet one goes still.
    let plain = json!({ "task": c, "text": "the build is green" });
    for _ in 0..100 {
        work.call(agent_a, "agents.tell", plain.clone())
            .await
            .unwrap();
    }
    let more = work.call(agent_a, "agents.tell", plain).await;
    assert_eq!(code(more), Code::Conflict);
    work.call(agent_a, "agents.tell", note).await.unwrap();
    // Its own bound is a hundred lines no message took yet: a loop too,
    // until that Task's next message takes them.
    let (d, _) = work.finish(None, "rest").await;
    let quietly = quiet(&d, "noted");
    for _ in 0..100 {
        let told = work.call(agent_a, "agents.tell", quietly.clone()).await;
        told.unwrap();
    }
    let more = work.call(agent_a, "agents.tell", quietly.clone()).await;
    assert_eq!(code(more), Code::Conflict);
    work.finish(Some(&d), "go on").await;
    work.call(agent_a, "agents.tell", quietly).await.unwrap();

    // From a Project its Person has not trusted it waits for their yes,
    // as a tell does, and let in it is a line still.
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let held = work.call(agent_a, "agents.tell", there).await.unwrap();
    assert_eq!(held["held"], json!(true));
    let view = home.until(&b, |view| open_question(view).is_some()).await;
    let answer = json!({ "item": open_question(&view).unwrap().id, "choice": "in" });
    (home.call(home.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = home.until(&b, |view| notices(view).len() == 2).await;
    assert_eq!(notices(&view)[1], far);
    assert_eq!(view.turns.len(), 1, "let in, it opens no turn");
}

#[tokio::test]
async fn an_agent_waits_for_another_tasks_turn_and_is_told_once_how_it_ended() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (a, va) = work.finish(None, "hello").await;
    let (c, _) = work.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |waits: Result<Value, banda_kernel::Refusal>| waits.unwrap_err().code;
    let on = |task: &Value| json!({ "task": task });

    // Only an Agent, for another Task of its Project that is there.
    let person = work.call(work.person(), "agents.wait", on(&c)).await;
    assert_eq!(code(person), Code::Invalid);
    assert_eq!(
        code(work.call(agent_a, "agents.wait", on(&a)).await),
        Code::Invalid
    );
    let none = json!({ "task": uuid::Uuid::now_v7() });
    assert_eq!(
        code(work.call(agent_a, "agents.wait", none).await),
        Code::NotFound
    );

    // C rests now: A is told as its next turn ends, with what it replied.
    let waits = work.call(agent_a, "agents.wait", on(&c)).await.unwrap();
    assert_eq!(waits, json!({ "goes_on": false }));
    work.finish(Some(&c), "count again").await;
    let told = work.until(&a, settled(2)).await;
    let news = agent_reads(&told).first().cloned();
    let news = news.expect("Banda's line is in the Task");
    assert!(news.starts_with("Task \"good day\""), "{news}");
    assert!(news.contains("You said: count again"), "{news}");
    // Its Person reads a sentence of their own, the Task by its ID (#4731).
    let ended = "A Task this Agent waited on ended its turn.".to_owned();
    assert_eq!(person_lines(&told), [(ended, Some(c.clone()))]);
    // Once: C's next turn tells it nothing.
    work.finish(Some(&c), "and once more").await;
    assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);

    // While a turn of C runs, it says so; a message taken back behind it
    // ended no turn, and the watch stays.
    let running = work.waiting(Some(&c)).await;
    let waits = work.call(agent_a, "agents.wait", on(&c)).await.unwrap();
    assert_eq!(waits, json!({ "goes_on": true }));
    let queued = work.send(Some(&c), "and then").await;
    (work.on_turn("agents.withdraw", &queued["turn"]).await).unwrap();
    assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);
    // The turn that ran ends, stopped: now it is told.
    (work.on_turn("agents.stop", &running["turn"]).await).unwrap();
    let told = work.until(&a, settled(3)).await;
    assert_eq!(told.turns.len(), 3);
    let stopped = "A Task this Agent waited on ended its turn, which was stopped.".to_owned();
    assert_eq!(person_lines(&told)[1], (stopped, Some(c.clone())));

    // C deleted while A waits for it: A is told so, and waits no longer.
    let turns = work.thread(&a).await.turns.len();
    work.call(agent_a, "agents.wait", on(&c)).await.unwrap();
    work.archive(work.person(), &c, true).await.unwrap();
    work.delete(work.person(), &c).await.unwrap();
    let told = work.until(&a, settled(turns + 1)).await;
    let gone = agent_reads(&told).last().cloned();
    let gone = gone.expect("Banda's line is in the Task");
    assert!(gone.contains("was deleted, and the watch"), "{gone}");
    let person = person_lines(&told);
    // Gone, it is named by its title, as the window reads it no more.
    let deleted = "A Task this Agent waited on, \"good day\", was deleted.".to_owned();
    assert_eq!(person.last(), Some(&(deleted, None)));
}

#[tokio::test]
async fn an_agent_waits_for_a_task_of_another_project_and_is_told_once() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |waits: Result<Value, banda_kernel::Refusal>| waits.unwrap_err().code;
    let on = json!({ "task": b, "project": home.project });
    let wait = || work.call(agent_a, "agents.wait", on.clone());
    let ended = || async { work.events_of(&a, "wait.ended").await.len() };

    // For a Task there is, from a Project its Person trusts.
    let none = json!({ "task": uuid::Uuid::now_v7(), "project": home.project });
    assert_eq!(
        code(work.call(agent_a, "agents.wait", none).await),
        Code::NotFound
    );
    let trust = |trusted: bool| json!({ "project": work.project, "trusted": trusted });
    let person = work.person();
    let trusts = work.call_in(None, person, "projects.trust", trust(false));
    trusts.await.unwrap();
    assert_eq!(code(wait().await), Code::Forbidden);
    let trusts = work.call_in(None, person, "projects.trust", trust(true));
    trusts.await.unwrap();
    // A wait that Project refused is kept no longer.
    assert_eq!(ended().await, 2);

    // B rests now: A is told as its next turn ends, with what it replied.
    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));
    home.finish(Some(&b), "count again").await;
    let told = work.until(&a, settled(2)).await;
    let news = agent_reads(&told).first().cloned();
    let news = news.expect("Banda's line is in the Task");
    assert!(news.starts_with("Task \"good day\""), "{news}");
    assert!(news.contains("You said: count again"), "{news}");
    assert_eq!(ended().await, 3);
    // Once: B's next turn tells it nothing.
    home.finish(Some(&b), "and once more").await;
    assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);

    // B deleted while A waits for it: A is told so, and waits no longer.
    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));
    home.archive(home.person(), &b, true).await.unwrap();
    home.delete(home.person(), &b).await.unwrap();
    let told = work.until(&a, settled(3)).await;
    let gone = agent_reads(&told).last().cloned();
    let gone = gone.expect("Banda's line is in the Task");
    assert!(gone.contains("was deleted, and the watch"), "{gone}");
    assert_eq!(ended().await, 4);
}
