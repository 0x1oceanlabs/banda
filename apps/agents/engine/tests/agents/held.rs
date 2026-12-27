use super::*;

/// A message from a Project its Person has not trusted is held (ADR
/// 0166, decision 3): the Task asks them, and their answer lets it in or
/// refuses it.
#[tokio::test]
async fn a_message_from_a_project_not_trusted_waits_for_the_persons_yes() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let agent_a = agent_of(&va);
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let open = |view: &ThreadView| {
        let asks = |item: &&Item| {
            let open = QuestionState::Open;
            matches!(&item.body, Body::Question { state, .. } if *state == open)
        };
        view.items.iter().rev().find(asks).cloned()
    };
    let answer = |item: ItemId, choice: &'static str| {
        let answer = json!({ "item": item, "choice": choice });
        home.call(home.person(), "agents.answer", answer)
    };

    // Held: B asks its Person, with who wrote and what, and takes no turn.
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let held = work.call(agent_a, "agents.send", ask.clone()).await;
    assert_eq!(held.unwrap()["held"], json!(true));
    let view = home.until(&b, |view| open(view).is_some()).await;
    assert_eq!(view.turns.len(), 1);
    let question = open(&view).unwrap();
    let Body::Question {
        title,
        note,
        choices,
        ..
    } = &question.body
    else {
        panic!("a Question")
    };
    assert!(
        title.starts_with("Let in a message from \"hello\""),
        "{title}"
    );
    assert_eq!(note.as_deref(), Some("count"));
    // Its card says who wrote and what, under the word Held.
    let listed = home.listed(&b).await;
    assert_eq!(listed.asking[0].held.as_deref(), Some("hello: count"));
    // One of each Task that writes: the next is refused at once.
    let more = work.call(agent_a, "agents.send", ask.clone()).await;
    assert_eq!(more.unwrap_err().code, Code::Conflict);
    let ids: Vec<_> = choices.iter().map(|choice| choice.id.as_str()).collect();
    assert_eq!(ids, ["in", "always", "refuse"]);
    assert_eq!(choices[1].name, "Let it in, and always from Work");

    // Refused: B takes nothing, and A's Agent is told so by Banda.
    answer(question.id, "refuse").await.unwrap();
    let told = work.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    // In this Project's own words, by that Task's ID: its title is its
    // Project's word (#3035).
    let id = b.as_str().unwrap();
    assert_eq!(
        news,
        format!(
            "Your message to Task {id} was refused by its Person. Nothing more comes of it, and \
             no watch is set."
        )
    );
    assert_eq!(home.until(&b, settled(1)).await.turns.len(), 1);

    // Let in: B reads it in a turn of its own, and its answer comes back.
    let held = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert_eq!(held["held"], json!(true));
    let view = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&view).unwrap().id, "in").await.unwrap();
    assert_eq!(home.until(&b, settled(2)).await.turns.len(), 2);
    assert_eq!(work.until(&a, settled(3)).await.turns.len(), 3);

    // "Always": this one is let in, and the next of its Project is held
    // no more, though that Project is trusted no more than it was.
    let held = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert_eq!(held["held"], json!(true));
    let view = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&view).unwrap().id, "always").await.unwrap();
    assert_eq!(home.until(&b, settled(3)).await.turns.len(), 3);
    work.until(&a, settled(4)).await;
    let inbound = || home.call(home.person(), "agents.inbound", json!({}));
    let says = inbound().await.unwrap();
    assert_eq!(says["untrusted"], "hold");
    let from = json!([{ "project": work.project, "name": "Work", "says": "accept" }]);
    assert_eq!(says["projects"], from);
    let sent = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert!(sent.get("held").is_none(), "{sent}");
    assert_eq!(home.until(&b, settled(4)).await.turns.len(), 4);
    work.until(&a, settled(5)).await;

    // The Project's own word: forgotten for that one, and every Project
    // not trusted refused at once, or taken.
    let set = |says: Value| home.call(home.person(), "agents.set_inbound", says);
    set(json!({ "project": work.project })).await.unwrap();
    set(json!({ "says": "refuse" })).await.unwrap();
    assert_eq!(inbound().await.unwrap()["projects"], json!([]));
    let refused = work.call(agent_a, "agents.send", ask.clone()).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused}");
    set(json!({ "says": "accept" })).await.unwrap();
    let sent = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert!(sent.get("held").is_none(), "{sent}");
    assert_eq!(home.until(&b, settled(5)).await.turns.len(), 5);
    work.until(&a, settled(6)).await;
    // What is said of one Project goes before what is said of them all,
    // and holds once its Person trusts it too.
    let of_work = json!({ "project": work.project, "says": "refuse" });
    set(of_work).await.unwrap();
    let refused = work.call(agent_a, "agents.send", ask.clone()).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let trust = json!({ "project": work.project, "trusted": true });
    let trusts = work.call_in(None, work.person(), "projects.trust", trust);
    trusts.await.unwrap();
    let refused = work.call(agent_a, "agents.send", ask).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    // A key that is not one is refused, and forgets nothing.
    let wrong = set(json!({ "project": work.project, "say": "accept" })).await;
    assert_eq!(wrong.unwrap_err().code, Code::Invalid);
    assert_eq!(inbound().await.unwrap()["projects"][0]["says"], "refuse");
}

/// What is held is an Agent's word: a row that names a Person as who wrote it,
/// as only a Project's file may, comes in as no one's, whatever is answered.
#[tokio::test]
async fn a_held_word_no_agent_wrote_does_not_come_in() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (_, sender) = work.at_work().await;
    let (task, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let ask = json!({ "thread": task, "project": home.project, "text": "count" });
    let held = work.call(sender, "agents.send", ask).await.unwrap();
    let theirs = "UPDATE agents_held SET held = json_set(held, '$.author', json(?1))";
    let theirs =
        (store_in(root.path(), home.project).0).execute(theirs, [json!(home.person()).to_string()]);
    assert_eq!(theirs.unwrap(), 1);

    let answer = json!({ "item": held["item"], "choice": "in" });
    let answers = home.call(home.person(), "agents.answer", answer);
    answers.await.unwrap();
    let view = home.thread(&task).await;
    assert_eq!(view.turns.len(), 1);
    assert!(!texts(&view).iter().any(|text| text.ends_with("count")));
}

/// A Task closed for everyone holds no message for a yes it would refuse
/// (#5077): its sender, of a Project not trusted, is told, and the Task
/// asks no one. Reopened, it holds one again.
#[tokio::test]
async fn a_closed_task_holds_no_message_from_a_project_not_trusted() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (_, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    home.another_wrote(root.path(), &b);
    let close = || {
        let close = json!({ "thread": b, "close": true });
        home.call(home.person(), "agents.archive", close)
    };
    close().await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let send = || work.call(agent_of(&va), "agents.send", ask.clone());
    let refused = send().await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(
        refused.message.contains("closed for everyone"),
        "{refused:?}"
    );
    // Nor a quiet word, which would ask its Person too.
    let mut word = ask.clone();
    word["quiet"] = json!(true);
    let quiet = work.call(agent_of(&va), "agents.tell", word).await;
    assert_eq!(quiet.unwrap_err().code, Code::Conflict);
    let listed = home.listed(&b).await;
    assert!(listed.asking.is_empty() && listed.is_archived());

    // Reopened, it holds one, and is not closed over it until its Person
    // answered.
    home.archive(home.person(), &b, false).await.unwrap();
    assert!(home.listed(&b).await.can.unwrap().close);
    // Nor over one a side chat of it holds, which is closed with it.
    let side = home.side_chat(&b).await.unwrap();
    home.finish(Some(&side), "aside").await;
    for to in [&b, &side] {
        let mut ask = ask.clone();
        ask["thread"] = to.clone();
        let held = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
        assert_eq!(held["held"], json!(true));
        assert!(!home.listed(&b).await.can.unwrap().close);
        assert_eq!(close().await.unwrap_err().code, Code::Conflict);
        let refuse = json!({ "item": held["item"], "choice": "refuse" });
        let answers = home.call(home.person(), "agents.answer", refuse);
        answers.await.unwrap();
    }
    close().await.unwrap();
}

/// A side chat of a Task closed for everyone runs nothing new either
/// (#5077): what it waited for is a line its Agent reads once the Task is
/// reopened, as in the Task itself, and opens no turn; a time that comes
/// again says nothing meanwhile.
#[tokio::test]
async fn what_a_side_chat_of_a_closed_task_waited_for_opens_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (task, _) = work.finish(None, "hello").await;
    let (other, _) = work.finish(None, "elsewhere").await;
    let side = work.side_chat(&task).await.unwrap();
    let (_, view) = work.finish(Some(&side), "aside").await;
    let news = json!({ "task": other, "to": "read it" });
    let once = json!({ "after": "1h", "to": "check it" });
    for wait in [news, once, json!({ "every": "1h" })] {
        let waits = work.call(agent_of(&view), "agents.wait", wait);
        waits.await.unwrap();
    }
    work.another_wrote(root.path(), &task);
    let close = json!({ "thread": task, "close": true });
    let closes = work.call(work.person(), "agents.archive", close);
    closes.await.unwrap();

    // Both hours come: the clock looks again as another Task is put off.
    let (sql, _) = store_in(root.path(), work.project);
    let due = banda_kernel::now_ms() - 60_000;
    let aged = "UPDATE agents_waits SET until = ?1 WHERE source = 'agents.time'";
    assert_eq!(sql.execute(aged, [due]).unwrap(), 2);
    let (third, _) = work.finish(None, "good day").await;
    let later = work.later(work.person(), &third, Some(in_an_hour()));
    later.await.unwrap();
    let next = || -> i64 {
        let until = "SELECT until FROM agents_waits WHERE subject LIKE 'every %'";
        sql.query_row(until, [], |row| row.get(0)).unwrap()
    };
    while next() == due {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    work.finish(Some(&other), "the news").await;
    // By its facts, not its view: that says it takes no rewind while its
    // Task is closed, which the Pane knows of the Task's row alone, so a
    // checkpoint of it would not hold (#5183).
    let mut said = Vec::new();
    while said.len() < 2 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        said = work.events_of(&side, "notice.posted").await;
    }

    // Reopened, it has both lines and no turn of its own, and takes a
    // message as ever.
    work.archive(work.person(), &task, false).await.unwrap();
    let told = work.thread(&side).await;
    let reads = agent_reads(&told);
    assert_eq!(reads.len(), 2, "{reads:?}");
    assert!(reads[0].contains("You meant to: check it"), "{reads:?}");
    assert!(!reads[0].contains("every 1 h"), "{reads:?}");
    assert!(reads[1].contains("You meant to: read it"), "{reads:?}");
    assert_eq!(told.turns.len(), 1, "no turn of its own");
    let (_, view) = work.finish(Some(&side), "what came?").await;
    assert_eq!(view.turns.len(), 2);
}

/// A message held for a day with no answer is let go (ADR 0166, decision
/// 3): its sender is told, and the Question closes.
#[tokio::test]
async fn a_message_held_for_a_day_is_let_go_and_its_sender_told() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let held = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    assert_eq!(held["held"], json!(true));
    let state = |view: &ThreadView| {
        view.items.iter().rev().find_map(|item| match &item.body {
            Body::Question { state, .. } => Some(*state),
            _ => None,
        })
    };
    let asked = |view: &ThreadView| state(view) == Some(QuestionState::Open);
    home.until(&b, asked).await;

    // A day on: the clock that wakes a put-off Task looks again as one is
    // put off.
    let store = root
        .path()
        .join(".data/projects")
        .join(home.project.to_string())
        .join("project.sqlite3");
    let sql = rusqlite::Connection::open(store).unwrap();
    let aged = sql.execute("UPDATE agents_held SET at = at - 86400001", []);
    assert_eq!(aged.unwrap(), 1);
    drop(sql);
    let (other, _) = home.finish(None, "good day").await;
    let later = home.later(home.person(), &other, Some(in_an_hour()));
    later.await.unwrap();

    let told = work.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    assert!(news.contains("did not answer within a day"), "{news}");
    let closed = |view: &ThreadView| state(view) == Some(QuestionState::Closed);
    let view = home.until(&b, closed).await;
    assert_eq!(view.turns.len(), 1);
}

/// A message held for a yes of one who was removed since goes in no more:
/// its Question closes (#5369).
#[test]
fn a_held_message_of_a_member_who_was_removed_is_let_go() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let store = |project| store_in(root, project).0;
    let ann = PersonId::new();
    let first = runtime();
    let (owner, project, task, asked) = first.block_on(async {
        let work = World::new(root).await;
        let (home, _) = work.beside("Home").await;
        let (asks, sender) = work.at_work().await;
        let (task, _) = home.finish(None, "hi there").await;
        let trust = json!({ "project": work.project, "trusted": false });
        let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
        untrusts.await.unwrap();
        let ask = json!({ "thread": task, "project": home.project, "text": "count" });
        let held = work.call(sender, "agents.send", ask).await;
        assert_eq!(held.unwrap()["held"], json!(true));
        (home.owner, home.project, task, (work.project, asks))
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    // It is hers, and she is removed while no engine runs.
    let hers = "UPDATE agents_held SET person = ?1";
    let hers = store(project).execute(hers, [ann.to_string()]);
    assert_eq!(hers.unwrap(), 1);
    for hers in ["agents_turns", "agents_asked"] {
        let hers = format!("UPDATE {hers} SET person = ?1");
        let hers = store(asked.0).execute(&hers, [ann.to_string()]);
        assert_eq!(hers.unwrap(), 1);
    }
    for role in [json!("member"), Value::Null] {
        roles::write_role(&root.join(".machine"), owner, ann, role);
    }

    runtime().block_on(async {
        let home = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let closed = |view: &ThreadView| {
            view.items.iter().any(|item| {
                matches!(&item.body, Body::Question { state, .. } if *state == QuestionState::Closed)
            })
        };
        let view = home.until(&task, closed).await;
        assert_eq!(view.turns.len(), 1);
        let held = "SELECT COUNT(*) FROM agents_held";
        let held = store(project).query_row(held, [], |row| row.get::<_, i64>(0));
        assert_eq!(held.unwrap(), 0);
        // Her Task that sent it says so by the message alone: no new turn.
        let work = home.of(asked.0);
        let said = |view: &ThreadView| {
            (view.items.iter()).any(|item| {
                matches!(&item.body, Body::Sent { sent } if json!(sent.state) == json!("refused"))
            })
        };
        let view = work.until(&asked.1, said).await;
        assert_eq!(view.turns.len(), 1);
    });
}

/// The answer of a Task of a Project its Person has not trusted meets
/// the rule a message from it meets (ADR 0166, decision 3, amended
/// 2026-12-11): it is held, and opens no turn until they let it in.
/// Refused, the Agent that asked hears so once, and the Task that
/// answered nothing; "always" takes the next one at once.
#[tokio::test]
async fn an_answer_from_a_project_not_trusted_waits_for_the_persons_yes() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let answer = |item: ItemId, choice: &'static str| {
        let answer = json!({ "item": item, "choice": choice });
        work.call(work.person(), "agents.answer", answer)
    };
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let asks = || work.call(agent_a, "agents.send", ask.clone());
    let answers = async || {
        let posted = work.posted_answers(&a).await;
        posted.iter().filter(|a| **a == json!(true)).count()
    };

    // Held: the message goes, as Work is trusted there, and its answer
    // waits in A for its Person, in no turn of its own.
    assert!(asks().await.unwrap().get("held").is_none());
    let view = work.until(&a, asking).await;
    let question = open_question(&view).unwrap();
    let Body::Question { title, note, .. } = &question.body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hi there\" in Home, a Project you have not trusted?"
    );
    assert!(note.is_some(), "its first words are the Question's line");
    assert_eq!((view.turns.len(), answers().await), (1, 0));
    assert_eq!(sent(&view), ["sent to hi there: count (Delivered)"]);

    // Refused: A's Agent is told once, and its entry says so. B, which
    // asked for nothing, is told nothing.
    answer(question.id, "refuse").await.unwrap();
    let view = work.until(&a, |view| !notices(view).is_empty()).await;
    // By its ID: its title is its Project's word, which was not let in.
    let id = b.as_str().unwrap();
    let refused =
        format!("The answer of Task {id} was refused by your Person. Nothing more comes of it.");
    assert_eq!(notices(&view), [refused]);
    assert_eq!(sent(&view), ["sent to hi there: count (Refused)"]);
    let why = sent_why(&view);
    assert_eq!(why.as_deref(), Some("its answer was not let in"));
    assert_eq!(answers().await, 0);
    let there = home.until(&b, settled(2)).await;
    assert!(notices(&there).is_empty(), "{:?}", texts(&there));

    // "Always": this one comes in as an answer, and the next of its
    // Project is held no more, though it is trusted no more than it was.
    asks().await.unwrap();
    let view = work.until(&a, asking).await;
    let always = open(&view).unwrap().0;
    answer(always, "always").await.unwrap();
    let answered = |n: usize| {
        move |view: &ThreadView| {
            sent(view)
                .iter()
                .filter(|s| s.ends_with("(Answered)"))
                .count()
                == n
        }
    };
    work.until(&a, answered(1)).await;
    assert_eq!(answers().await, 1);
    asks().await.unwrap();
    let view = work.until(&a, answered(2)).await;
    assert!(!asking(&view), "{:?}", texts(&view));
    assert_eq!(answers().await, 2);
    assert_eq!(notices(&view).len(), 1, "{:?}", texts(&view));
}

/// A Task that holds an answer is deleted all the same: the answer is
/// let go of with it, and nothing is written into a Task that leaves.
#[tokio::test]
async fn a_task_that_holds_an_answer_is_deleted_and_the_answer_let_go() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    work.until(&a, asking).await;
    work.archive(work.person(), &a, true).await.unwrap();
    work.delete(work.person(), &a).await.unwrap();
    assert!(!work.lists(&a).await);
    // The Task that answered hears nothing of it.
    let there = home.until(&b, settled(2)).await;
    assert!(notices(&there).is_empty(), "{:?}", texts(&there));
}

/// A message held for a Task is refused as the Task is deleted, and its
/// sender told: nothing is left to let it in.
#[tokio::test]
async fn a_task_that_holds_a_message_is_deleted_and_its_sender_told() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_a, "agents.send", ask).await.unwrap();
    home.until(&b, asking).await;
    home.archive(home.person(), &b, true).await.unwrap();
    home.delete(home.person(), &b).await.unwrap();
    let refused = |view: &ThreadView| sent(view) == ["sent to : count (Refused)"];
    work.until(&a, refused).await;
}

/// A Task that holds an answer takes it along as it moves to another
/// Project, as it takes its Question: its Person lets it in there, and
/// its Agent gets it in a turn of its own (#3142).
#[tokio::test]
async fn a_task_that_holds_an_answer_takes_it_along_to_another_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (there, _) = work.beside("There").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    work.until(&a, asking).await;
    work.move_to(work.person(), &a, there.project)
        .await
        .unwrap();

    let view = there.until(&a, asking).await;
    let question = open_question(&view).unwrap().id;
    let answer = json!({ "item": question, "choice": "in" });
    (there.call(there.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = there.until(&a, settled(2)).await;
    assert_eq!(answered_by(&view), Some(b));
    let let_in = |said: &String| !said.contains("not let in");
    assert!(notices(&view).iter().all(let_in), "{:?}", texts(&view));
}

/// A failed turn that another Project's Task asked still answers it when
/// it is tried again where its Task went: in a third Project, in the
/// asking Task's own, in its first by way of that one, in the asking
/// one's once that Task left it, and where both went: what one Task of a
/// Project answers another is held for no yes, trusted or not (#3738).
#[tokio::test]
async fn a_failed_turn_tried_again_where_its_task_went_answers_who_asked() {
    const WORK: usize = 0;
    const HOME: usize = 1;
    const THIRD: usize = 2;
    // Whether the asking Task goes to the third, and the way of the asked.
    for (asker_goes, way) in [
        (false, &[THIRD][..]),
        (false, &[WORK]),
        (false, &[WORK, HOME]),
        (true, &[WORK]),
        (true, &[THIRD]),
    ] {
        let root = tempfile::tempdir().unwrap();
        let work = World::new(root.path()).await;
        let (home, _) = work.beside("Home").await;
        let (third, _) = work.beside("Third").await;
        let worlds = [&work, &home, &third];
        let (a, va) = work.finish(None, "hello").await;
        let (b, _) = home.finish(None, "hi there").await;
        let ask = json!({ "thread": b, "project": home.project, "text": "fail now" });
        let sent = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
        // Its answer, how often it came: each time that the turn failed.
        let answers = |count: usize| {
            move |view: &ThreadView| {
                let failed = |said: &&String| said.starts_with("message: Its turn ended failed: ");
                texts(view).iter().filter(failed).count() == count
            }
        };
        work.until(&a, answers(1)).await;
        work.until(&a, settled(2)).await;

        let mut asks_in = &work;
        if asker_goes {
            let goes = work.move_to(work.person(), &a, third.project);
            goes.await.unwrap();
            let trust = json!({ "project": third.project, "trusted": false });
            let untrusts = third.call_in(None, third.person(), "projects.trust", trust);
            untrusts.await.unwrap();
            asks_in = &third;
        }
        let mut there = &home;
        for &to in way {
            let goes = there.move_to(there.person(), &b, worlds[to].project);
            goes.await.unwrap();
            there = worlds[to];
        }
        let (state, _) = there.retried(&sent).await;
        assert_eq!(state, TurnState::Failed, "{asker_goes} {way:?}");
        asks_in.until(&a, answers(2)).await;
    }
}

/// A message held for a Task goes with it to another Project as an
/// answer does: its Person lets it in there, and its sender hears the
/// answer, in the sender's own Project too (#3142; one rule for both, the
/// central session's word).
#[tokio::test]
async fn a_task_that_holds_a_message_takes_it_along_to_another_project() {
    for into_the_senders in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let work = World::new_with(root.path(), named("arc")).await;
        let (home, _) = work.beside("Home").await;
        let (other, _) = work.beside("There").await;
        let there = if into_the_senders { &work } else { &other };
        let (b, _) = home.finish(None, "hi there").await;
        let (a, agent_a) = work.at_work().await;
        let trust = json!({ "project": work.project, "trusted": false });
        let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
        untrusts.await.unwrap();

        let ask = json!({ "thread": b, "project": home.project, "text": "count" });
        work.call(agent_a, "agents.send", ask).await.unwrap();
        home.until(&b, asking).await;
        home.move_to(home.person(), &b, there.project)
            .await
            .unwrap();
        assert_eq!(sent(&work.thread(&a).await), ["sent to : count (Held)"]);

        let view = there.until(&b, asking).await;
        let question = open_question(&view).unwrap().id;
        let answer = json!({ "item": question, "choice": "in" });
        (there.call(there.person(), "agents.answer", answer))
            .await
            .unwrap();
        let answered = |view: &ThreadView| sent(view) == ["sent to hi there: count (Answered)"];
        let view = work.until(&a, answered).await;
        // The turn it opened is theirs whose Agent asked, held or not (#5369).
        if into_the_senders {
            let whose = store_in(root.path(), work.project).0.query_row(
                "SELECT person FROM agents_turns WHERE thread = ?1 AND opener = 'asked'",
                [b.as_str().unwrap()],
                |row| row.get::<_, Option<String>>(0),
            );
            assert_eq!(whose.unwrap(), Some(work.owner.to_string()));
        }
        // Of this machine, its card names none, whichever road it took.
        assert_eq!(sent_to(&view).machine, None);
    }
}

/// What became of a held message reaches its sender though the Task that
/// held it moved to the sender's Project, and so though the sender went
/// on from there: refused, its Agent hears so; a tell let in, its entry
/// says it was delivered (#3738).
#[tokio::test]
async fn a_message_held_by_a_task_that_moved_to_its_senders_project_is_told_of() {
    for sender_goes in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let work = World::new(root.path()).await;
        let (home, _) = work.beside("Home").await;
        let (third, _) = work.beside("Third").await;
        let (b, _) = home.finish(None, "hi there").await;
        let (c, _) = home.finish(None, "good day").await;
        let (a, agent_a) = work.at_work().await;
        let trust = json!({ "project": work.project, "trusted": false });
        let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
        untrusts.await.unwrap();

        let ask = json!({ "thread": b, "project": home.project, "text": "count" });
        work.call(agent_a, "agents.send", ask).await.unwrap();
        let tell = json!({ "task": c, "project": home.project, "text": "news" });
        work.call(agent_a, "agents.tell", tell).await.unwrap();
        for held in [&b, &c] {
            home.until(held, asking).await;
            let goes = home.move_to(home.person(), held, work.project);
            goes.await.unwrap();
        }
        let mut sender = &work;
        if sender_goes {
            work.rests(&a).await;
            let goes = work.move_to(work.person(), &a, third.project);
            goes.await.unwrap();
            sender = &third;
        }
        for (held, choice) in [(&b, "refuse"), (&c, "in")] {
            let question = open_question(&work.thread(held).await).unwrap().id;
            work.answer(question, choice).await;
        }
        let told = |view: &ThreadView| {
            sent_stand(1, "(Refused)")(view) && sent_stand(1, "(Delivered)")(view)
        };
        let view = sender.until(&a, told).await;
        let id = b.as_str().unwrap();
        let line = format!("Your message to Task {id} was refused by its Person.");
        let says = notices(&view);
        let says = says.iter().filter(|said| said.starts_with(&line));
        assert_eq!(says.count(), 1, "{:?}", texts(&view));
    }
}

/// A Project that takes no word from another by name takes no answer
/// from it either: the Agent that asked hears so, once. The word is said
/// while the Task there works: said before, the ask does not go at all.
#[tokio::test]
async fn an_answer_from_a_project_this_one_refuses_is_not_let_in_and_its_asker_told() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.at_work().await;
    let (a, agent_a) = work.at_work().await;

    // The ask waits behind the turn that runs there.
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_a, "agents.send", ask).await.unwrap();
    let refuse = json!({ "project": home.project, "says": "refuse" });
    (work.call(work.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    let running = json!(home.thread(&b).await.turns[0].id);
    home.on_turn("agents.stop", &running).await.unwrap();
    (home.call(home.person(), "agents.resume", json!({ "thread": b })))
        .await
        .unwrap();

    let view = work.until(&a, |view| !notices(view).is_empty()).await;
    let id = b.as_str().unwrap();
    let refused = format!(
        "The answer of Task {id} was not let in: Your Project takes no word from that Task's \
         Project: your Person said so. Nothing more comes of it."
    );
    assert_eq!(notices(&view), [refused]);
    assert!(!asking(&view), "{:?}", texts(&view));
    assert_eq!(sent(&view), ["sent to notes: count (Refused)"]);
    assert!(
        work.posted_answers(&a)
            .await
            .iter()
            .all(|a| *a != json!(true))
    );
}

/// A `send` to a Project this one takes no word from, by name, is refused
/// as it is sent: its answer could not come back, so the Task there is
/// not put to work. A `tell` asks for no answer and goes; with the word
/// taken back, the `send` goes too.
#[tokio::test]
async fn a_send_to_a_project_this_one_refuses_by_name_does_not_go() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let says = |says: Value| {
        let said = json!({ "project": home.project, "says": says });
        work.call(work.person(), "agents.set_inbound", said)
    };
    says(json!("refuse")).await.unwrap();

    let to = |text: &str| json!({ "thread": b, "project": home.project, "text": text });
    let refused = (work.call(agent_a, "agents.send", to("count")))
        .await
        .unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::Forbidden);
    assert_eq!(
        refused.message,
        "Your Project takes no word from that one, as your Person said, so its answer could \
         not come back. `tell` asks for none."
    );
    assert!(sent(&work.thread(&a).await).is_empty(), "nothing went");

    // A tell goes, and the Task there has had no turn for the ask.
    (work.call(agent_a, "agents.tell", to("it is Monday")))
        .await
        .unwrap();
    let there = home.until(&b, settled(2)).await;
    assert!(!texts(&there).contains(&"message: count".to_owned()));

    // With the word taken back, the send goes and its answer comes in.
    says(Value::Null).await.unwrap();
    (work.call(agent_a, "agents.send", to("count")))
        .await
        .unwrap();
    let answered = |view: &ThreadView| sent(view).iter().any(|sent| sent.ends_with("(Answered)"));
    work.until(&a, answered).await;
}

/// Between machines, the answering machine says whether its Project is
/// trusted, as the sending one says of a message: an answer from one
/// that is not is held, and names its machine. One whose receipt was
/// lost on the way comes twice, and asks once.
#[tokio::test]
async fn an_answer_from_another_machine_not_trusted_is_held_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { cut, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let trust = json!({ "project": on_arc.project, "trusted": false });
    let untrusts = on_arc.call_in(None, on_arc.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    // What arc brings the Mac next, the answer, runs there and is lost.
    cut.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    let view = on_mac.until(&b, asking).await;
    let question = open_question(&view).unwrap();
    let Body::Question { title, .. } = &question.body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hello\" in Work on arc, a Project you have not trusted?"
    );
    assert!(
        !cut.load(SeqCst),
        "the answer went by the road that loses it"
    );

    // Refused, and carried again since: no second Question, no second word.
    let answer = json!({ "item": question.id, "choice": "refuse" });
    (on_mac.call(on_mac.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = on_mac.until(&b, settled(2)).await;
    assert_eq!(notices(&view).len(), 1, "{:?}", texts(&view));
    assert!(!asking(&view), "{:?}", texts(&view));
    let questions = view
        .items
        .iter()
        .filter(|item| matches!(item.body, Body::Question { .. }));
    assert_eq!(questions.count(), 1);
}

/// A Project the Person trusts, and holds the messages of by name, is
/// asked of as that: the Question says their own word, not that the
/// Project is not trusted (#3098).
#[tokio::test]
async fn a_message_held_by_the_persons_word_of_its_project_is_asked_of_as_that() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (_, agent_a) = work.at_work().await;
    let hold = json!({ "project": work.project, "says": "hold" });
    (home.call(home.person(), "agents.set_inbound", hold))
        .await
        .unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let sent = work.call(agent_a, "agents.send", ask).await.unwrap();
    assert_eq!(sent["held"], json!(true), "{sent}");
    let view = home.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert!(title.starts_with("Let in a message from \""), "{title}");
    assert!(
        title.ends_with("\" in Work? You set this Project's messages to wait for you."),
        "{title}"
    );
}

/// An engine from before says nothing of its Project's trust as it
/// carries an answer: this machine cannot know it, so the answer is held,
/// and its Question says the other Banda is older, not that the Project
/// is not trusted (ADR 0166, decision 3, amended 2026-12-11).
#[tokio::test]
async fn an_answer_an_older_engine_carries_is_held_and_its_question_says_so() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    // arc's Project is trusted, and its engine does not say so.
    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    let view = on_mac.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hello\" in Work on arc? Banda on arc is older and does not say \
         whether its Project is trusted: update it."
    );
    assert_eq!(view.turns.len(), 1, "the answer opened no turn");
}

/// Where the Person refuses every Project not trusted, an older engine's
/// answer is not one of theirs, as its Project's trust is not known: it
/// is held, and its Question says the other Banda is older (#3097).
#[tokio::test]
async fn an_answer_an_older_engine_carries_is_held_where_those_not_trusted_are_refused() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let refuse = json!({ "says": "refuse" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();

    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    let view = on_mac.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert!(title.contains("Banda on arc is older"), "{title}");
}

/// Banda's line of a message that came to nothing is this engine's own:
/// the words an engine from before sends for the Agent, with its Task's
/// title in them, reach no one, and the entry keeps why as it came
/// (#3035).
#[tokio::test]
async fn banda_words_its_own_line_of_what_an_older_engine_says_came_to_nothing() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, to_arc) = two_machines_with(arc.path(), mac.path(), named).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    // Sent in a turn, so its entry shows.
    let (a, agent_a) = on_arc.at_work().await;
    let hold = json!({ "project": on_arc.project, "says": "hold" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", hold))
        .await
        .unwrap();
    to_arc.unsaid.store(true, SeqCst);

    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let view = on_mac.until(&b, asking).await;
    let refuse = json!({ "item": open_question(&view).unwrap().id, "choice": "refuse" });
    (on_mac.call(on_mac.person(), "agents.answer", refuse))
        .await
        .unwrap();

    let refused = |view: &ThreadView| sent(view).iter().any(|sent| sent.ends_with("(Refused)"));
    let view = on_arc.until(&a, refused).await;
    let id = b.as_str().unwrap();
    let older = format!(
        "Your message to Task {id} came to nothing: Banda on that Task's machine is older, and \
         says how only to your Person. Nothing more comes of it, and no watch is set."
    );
    assert_eq!(notices(&view), [older]);
    let why = sent_why(&view);
    assert_eq!(why.as_deref(), Some("refused by its Person"));
}

/// A watch is kept by the door a message comes in by: a Project its
/// Person refused or holds by name watches nothing, though they trust it.
/// One they accept by name and do not trust does not either: "always" is
/// a word about messages (Roma, 2026-12-14). And the rule is asked again
/// as the news leaves (#3035).
#[tokio::test]
async fn a_watch_is_kept_only_where_the_door_lets_a_message_in() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let on = json!({ "task": b, "project": home.project });
    let wait = || work.call(agent_a, "agents.wait", on.clone());
    let says = |says: &'static str| {
        let said = json!({ "project": work.project, "says": says });
        home.call(home.person(), "agents.set_inbound", said)
    };

    for named in ["refuse", "hold"] {
        says(named).await.unwrap();
        let refused = wait().await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{named}");
        assert!(
            refused
                .message
                .contains("its Person said so of your Project"),
            "{named}: {}",
            refused.message
        );
    }

    says("accept").await.unwrap();
    let trust = |trusted: bool| json!({ "project": work.project, "trusted": trusted });
    let trusts = work.call_in(None, work.person(), "projects.trust", trust(false));
    trusts.await.unwrap();
    let refused = wait().await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert!(
        refused
            .message
            .contains("only once its Person trusts yours"),
        "{}",
        refused.message
    );

    let trusts = work.call_in(None, work.person(), "projects.trust", trust(true));
    trusts.await.unwrap();
    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));

    // Named after its watch was kept: it hears that the watch ended, and
    // none of what the Task replied.
    says("refuse").await.unwrap();
    home.finish(Some(&b), "count again").await;
    let view = work.until(&a, |view| !notices(view).is_empty()).await;
    let news = agent_reads(&view);
    assert!(news[0].contains("since you began to wait"), "{news:?}");
    assert!(!news[0].contains("count again"), "{news:?}");
}

/// And so of one named while the news waited for its machine, which may
/// be a day (#4860): the rule is asked as the news leaves.
#[tokio::test]
async fn news_that_waited_for_a_machine_away_leaves_out_what_its_person_said_no_to_since() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_mac.finish(None, "hello").await;
    let (b, _) = on_arc.finish(None, "good day").await;
    let on = json!({ "task": b, "project": on_arc.project });
    (on_mac.call(agent_of(&va), "agents.wait", on))
        .await
        .unwrap();

    away.store(true, SeqCst);
    on_arc.finish(Some(&b), "count again").await;
    let refuse = json!({ "project": on_mac.project, "says": "refuse" });
    (on_arc.call(on_arc.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    away.store(false, SeqCst);
    let view = on_mac.until(&a, |view| !notices(view).is_empty()).await;
    let news = agent_reads(&view);
    assert!(news[0].contains("since you began to wait"), "{news:?}");
    assert!(!news[0].contains("count again"), "{news:?}");
}

/// What the Person said of a Project by name stands for an older engine
/// too: refused by name while its answer was on the way, the answer is
/// refused, and no one is asked (#3097).
#[tokio::test]
async fn an_answer_an_older_engine_carries_is_refused_where_its_project_is_by_name() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, away, .. }) =
        two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    // The answer waits on arc for the Mac, which refuses arc's Project by
    // name meanwhile.
    unsaid.store(true, SeqCst);
    away.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    let refuse = json!({ "project": on_arc.project, "says": "refuse" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    away.store(false, SeqCst);

    // The outbox brings it again after a wait that doubles.
    let told = |view: &ThreadView| !notices(view).is_empty();
    let view = on_mac.until_within(Duration::from_secs(30), &b, told);
    let view = view.await;
    let news = notices(&view);
    assert!(
        news[0].contains("takes no word from that Task's Project"),
        "{news:?}"
    );
    assert!(open_question(&view).is_none(), "{:?}", texts(&view));
}

/// An older engine's answer the Person holds by name waits by their own
/// word, which the Question says, not that the other Banda is older
/// (#3098).
#[tokio::test]
async fn an_answer_an_older_engine_carries_held_by_name_is_asked_of_as_the_persons_word() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let hold = json!({ "project": on_arc.project, "says": "hold" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", hold))
        .await
        .unwrap();

    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    let view = on_mac.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hello\" in Work on arc? You set this Project's messages to wait \
         for you."
    );
}

/// A Task that holds an answer takes it along to another machine: the
/// one it lands on asks its Person there, and its Agent gets the answer
/// once they let it in (#3142).
#[cfg(unix)]
#[tokio::test]
async fn a_task_that_holds_an_answer_takes_it_along_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    on_mac.until(&b, asking).await;
    move_across(&on_mac, &on_arc, &b).await.unwrap();

    let view = on_arc.until(&b, asking).await;
    let question = open_question(&view).unwrap().id;
    let answer = json!({ "item": question, "choice": "in" });
    (on_arc.call(on_arc.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = on_arc.until(&b, settled(2)).await;
    assert_eq!(answered_by(&view), Some(a));
    assert!(!on_mac.lists(&b).await, "it left the Mac");
}

/// A message held for a Task goes with it to another machine: let in
/// there, it names the machine its sender is on, and its answer goes back
/// to the sender on the machine the Task left (#3142).
#[cfg(unix)]
#[tokio::test]
async fn a_task_that_holds_a_message_takes_it_along_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_mac.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = on_mac.at_work().await;
    let trust = json!({ "project": on_mac.project, "trusted": false });
    let untrusts = on_mac.call_in(None, on_mac.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    on_mac.call(agent_a, "agents.send", ask).await.unwrap();
    home.until(&b, asking).await;
    move_across(&home, &on_arc, &b).await.unwrap();

    let view = on_arc.until(&b, asking).await;
    let question = open_question(&view).unwrap().id;
    let answer = json!({ "item": question, "choice": "in" });
    (on_arc.call(on_arc.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = on_arc.until(&b, settled(2)).await;
    let from = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    assert_eq!(from.unwrap().machine.as_deref(), Some("m1pro"));
    let answered = |view: &ThreadView| sent(view) == ["sent to hi there: count (Answered)"];
    on_mac.until(&a, answered).await;
}

/// The news of a wait an older engine carries says nothing of its
/// Project's trust: Banda leaves out what that Task replied, and says its
/// Banda is older and to update it, not that the Person did not trust it.
#[tokio::test]
async fn the_news_of_a_wait_an_older_engine_carries_says_to_update_it() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    unsaid.store(true, SeqCst);
    let wait = json!({ "task": a, "project": on_arc.project });
    (on_mac.call(agent_of(&vb), "agents.wait", wait))
        .await
        .unwrap();
    on_arc.finish(Some(&a), "count").await;
    let view = on_mac.until(&b, settled(2)).await;
    let news = agent_reads(&view);
    assert_eq!(news.len(), 1, "{:?}", texts(&view));
    assert!(
        news[0].ends_with(
            "Banda leaves out what it replied: Banda on that Task's machine is older and does \
             not say whether its Project is trusted: update it there."
        ),
        "{news:?}"
    );

    // Where the Person refuses every Project not trusted, the reason is
    // the same: it is not known to be one (#3097).
    let refuse = json!({ "says": "refuse" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    let wait = json!({ "task": a, "project": on_arc.project });
    (on_mac.call(agent_of(&vb), "agents.wait", wait.clone()))
        .await
        .unwrap();
    on_arc.finish(Some(&a), "count").await;
    let view = on_mac.until(&b, settled(3)).await;
    let news = agent_reads(&view);
    assert!(news[1].contains("is older and does not say"), "{news:?}");

    // Where the Person holds that one Project, theirs is the reason.
    let hold = json!({ "project": on_arc.project, "says": "hold" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", hold))
        .await
        .unwrap();
    (on_mac.call(agent_of(&vb), "agents.wait", wait))
        .await
        .unwrap();
    on_arc.finish(Some(&a), "count").await;
    let view = on_mac.until(&b, settled(4)).await;
    let news = agent_reads(&view);
    assert!(news[2].contains("is your Person's to let in"), "{news:?}");
}

/// The news of a wait says what the Task replied, its Project's word:
/// from a Project its Person has not trusted, Banda says only that the
/// wait ended, and asks no one (ADR 0166, decision 3, amended 2026-12-11).
#[tokio::test]
async fn the_news_of_a_wait_on_a_project_not_trusted_leaves_out_its_reply() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let wait = json!({ "task": b, "project": home.project });
    (work.call(agent_of(&va), "agents.wait", wait.clone()))
        .await
        .unwrap();
    home.finish(Some(&b), "count").await;
    let view = work.until(&a, settled(2)).await;
    let news = agent_reads(&view);
    assert_eq!(news.len(), 1, "{:?}", texts(&view));
    let id = b.as_str().unwrap();
    assert!(
        news[0].starts_with(&format!("Task {id} ended a turn")),
        "{news:?}"
    );
    assert!(news[0].contains("is your Person's to let in"), "{news:?}");
    assert!(!news[0].contains("hi there"), "{news:?}");
    // Its Person reads a sentence of their own, the Task by its ID (#4731).
    let ended = "A Task this Agent waited on ended its turn or left.".to_owned();
    assert_eq!(person_lines(&view), [(ended, Some(b.clone()))]);
    assert!(!asking(&view), "{:?}", texts(&view));

    // "Accept" said of that Project takes its reply too.
    let accept = json!({ "project": home.project, "says": "accept" });
    (work.call(work.person(), "agents.set_inbound", accept))
        .await
        .unwrap();
    work.call(agent_of(&va), "agents.wait", wait).await.unwrap();
    home.finish(Some(&b), "count").await;
    let view = work.until(&a, settled(3)).await;
    assert!(
        agent_reads(&view)[1].starts_with("Task \"hi there\""),
        "{:?}",
        agent_reads(&view)
    );
}
