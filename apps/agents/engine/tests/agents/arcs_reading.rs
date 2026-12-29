use super::*;

/// Check what reached the Harness, including when a pre-existing Arc
/// resumes. No Person or Project instructions and no skill call needed.
#[tokio::test]
async fn only_an_arc_is_told_to_delegate_on_open_and_resume() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let agents = Agents::new(fake)
        .piped(pipe)
        .idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let delegates = || {
        let frame: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        frame["prompt"]
            .as_str()
            .unwrap()
            .contains("delegate in the background")
    };
    ask_session(&world, None).await;
    assert!(!delegates());

    let params = json!({ "harness": world.harness, "text": "which session", "arc": {} });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let arc = &sent["task"];
    let view = world.until(arc, settled(1)).await;
    let (session, process) = session_of(&view, &sent["turn"]);
    assert!(delegates());

    tokio::time::sleep(Duration::from_millis(600)).await;
    let (_, (again, other)) = ask_session(&world, Some(arc)).await;
    assert_ne!(process, other);
    assert_eq!(session, again);
    assert!(delegates());
}

/// `read` of a Task of another Project, with `project`, by `who`.
async fn read_across(
    world: &World,
    who: Participant,
    task: &Value,
    project: ProjectId,
    more: Value,
) -> Result<Value, banda_kernel::Refusal> {
    let mut ask = json!({ "task": task, "project": project });
    (ask.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
    world.call(who, "agents.entries", ask).await
}

/// An Arc reads a Task of a Project it hears as `read` there reads it
/// (ADR 0207, decision 1): a page, and a message whole, but not what a
/// call printed; and its read writes nothing in that Task.
#[tokio::test]
async fn an_arc_reads_a_task_of_a_project_it_hears_and_no_call_whole() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let reads = agent_of(&view);
    let (task, before) = work.finish(None, "run the tests").await;
    let read = |more| read_across(&home, reads, &task, work.project, more);

    let page = read(json!({})).await.unwrap();
    let there = json!({ "task": task });
    let there = work.call(work.agent(), "agents.entries", there).await;
    assert_eq!(page, there.unwrap(), "as its own Project reads it");

    let entries = page["entries"].as_array().unwrap();
    let whole = read(json!({ "entry": entries[0]["id"] })).await.unwrap();
    assert_eq!(whole["whole"]["body"]["text"], "run the tests");
    let call = (entries.iter())
        .find(|entry| entry["body"]["kind"] == "tool")
        .expect("its call");
    let refused = forbidden(read(json!({ "entry": call["id"] })).await);
    assert!(refused.contains("printed output stays there"), "{refused}");

    let after = work.thread(&task).await;
    assert_eq!(after.items, before.items, "the read writes nothing there");
}

/// Of another Project's Tasks, only an Arc reads, of a Project it hears
/// as its Person set it now, both trusted, and named out by neither
/// Person; no Arc's Task (ADR 0207, decision 1); and no one asks
/// `entries_for` but an Arc's engine.
#[tokio::test]
async fn only_an_arc_reads_another_projects_task_heard_trusted_and_not_named_out() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (third, _) = work.beside("Third").await;
    // The main Arc hears every Project (ADR 0187, decision 3): this one,
    // beside it, hears Work's alone.
    let (all, _) = third.finish(None, "all of it").await;
    make_arc(&third, &all, None).await;
    third.until(&all, |v| v.thread.main).await;
    let (arc, view) = home.finish(None, "work's").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let reads = agent_of(&view);
    let (task, _) = work.finish(None, "the word is heron").await;
    let read = |who, task, project| read_across(&home, who, task, project, json!({}));
    read(reads, &task, work.project).await.unwrap();

    // An Agent of a Task that is no Arc.
    let (_, other) = home.finish(None, "no Arc").await;
    let refused = forbidden(read(agent_of(&other), &task, work.project).await);
    assert!(refused.starts_with("Only an Arc"), "{refused}");
    // A Project the Arc does not hear.
    let (far, _) = third.finish(None, "not heard").await;
    let refused = forbidden(read(reads, &far, third.project).await);
    assert!(refused.contains("does not hear that Project"), "{refused}");
    // An Arc's Task.
    let (of_arc, _) = work.finish(None, "another Arc").await;
    make_arc(&work, &of_arc, Some(vec![third.project])).await;
    let refused = forbidden(read(reads, &of_arc, work.project).await);
    assert!(refused.starts_with("An Arc's Task"), "{refused}");
    // Asked of that Project straight, by no Arc's engine.
    let straight = json!({ "task": task });
    forbidden(work.call(reads, "agents.entries_for", straight).await);

    // That Project's Person holds the Arc's Project's words by name.
    let said = |says: Value| {
        let said = json!({ "project": home.project, "says": says });
        work.call(work.person(), "agents.set_inbound", said)
    };
    said(json!("hold")).await.unwrap();
    let refused = forbidden(read(reads, &task, work.project).await);
    assert!(refused.contains("not shown to yours"), "{refused}");
    said(Value::Null).await.unwrap();
    read(reads, &task, work.project).await.unwrap();
    // And the Arc's Person holds that Project's.
    let said = json!({ "project": work.project, "says": "refuse" });
    (home.call(home.person(), "agents.set_inbound", said))
        .await
        .unwrap();
    let refused = forbidden(read(reads, &task, work.project).await);
    assert!(refused.starts_with("Your Person holds"), "{refused}");
    let said = json!({ "project": work.project });
    (home.call(home.person(), "agents.set_inbound", said))
        .await
        .unwrap();

    // Either Project not trusted.
    for (untrusted, says) in [(&work, "That Project"), (&home, "This Project")] {
        let trust = |trusted| {
            let trust = json!({ "project": untrusted.project, "trusted": trusted });
            work.call_in(None, work.person(), "projects.trust", trust)
        };
        trust(false).await.unwrap();
        let refused = forbidden(read(reads, &task, work.project).await);
        assert!(refused.starts_with(says), "{refused}");
        trust(true).await.unwrap();
    }
    read(reads, &task, work.project).await.unwrap();

    // What it hears, set again, holds at once.
    make_arc(&home, &arc, Some(vec![work.project, third.project])).await;
    read(reads, &far, third.project).await.unwrap();
    make_arc(&home, &arc, Some(vec![third.project])).await;
    let refused = forbidden(read(reads, &task, work.project).await);
    assert!(refused.contains("does not hear that Project"), "{refused}");
}

/// An Arc searches the messages of a Project it hears, by the rule it
/// reads them by, and reads on from a hit whole (#4898): no hit in an
/// Arc's Task there, none for an Agent that is no Arc, and no one asks
/// `search_for` but an Arc's engine.
#[tokio::test]
async fn an_arc_searches_a_project_it_hears_as_it_reads_it() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let reads = agent_of(&view);
    let (task, _) = work.finish(None, "the heron nests by the mill").await;
    let (of_arc, first) = work.finish(None, "remember the heron is the Arc's").await;
    make_arc(&work, &of_arc, Some(vec![home.project])).await;
    // Nor in its fork, which holds its conversation too.
    let fork = json!({ "turn": first.turns[0].id });
    (work.call(work.person(), "agents.fork", fork).await).unwrap();
    let search = |who| {
        let ask = json!({ "words": "heron", "project": work.project });
        home.call(who, "agents.search", ask)
    };

    let found = search(reads).await.unwrap();
    let threads: Vec<&Value> = (found.as_array().unwrap().iter())
        .map(|hit| &hit["thread"])
        .collect();
    assert_eq!(
        threads,
        [&json!(task)],
        "no hit in an Arc's Task there, nor its fork"
    );
    let more = json!({ "entry": found[0]["item"] });
    let whole = read_across(&home, reads, &task, work.project, more).await;
    let whole = whole.unwrap()["whole"]["body"]["text"].clone();
    assert!(whole.as_str().unwrap().contains("heron nests"), "{whole}");

    let (_, other) = home.finish(None, "no Arc").await;
    let refused = forbidden(search(agent_of(&other)).await);
    assert!(refused.starts_with("Only an Arc"), "{refused}");
    let straight = json!({ "words": "heron" });
    forbidden(work.call(reads, "agents.search_for", straight).await);
    let trust = |trusted| {
        let trust = json!({ "project": work.project, "trusted": trusted });
        work.call_in(None, work.person(), "projects.trust", trust)
    };
    trust(false).await.unwrap();
    let refused = forbidden(search(reads).await);
    assert!(refused.starts_with("That Project"), "{refused}");
    trust(true).await.unwrap();
}

/// An Arc searches a Project on its Person's other machine, asked there
/// (#4898); with that machine away, it is told so.
#[tokio::test]
async fn an_arc_searches_a_project_on_its_persons_other_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (task, _) = on_mac.finish(None, "the word is heron").await;
    let (all, view) = on_arc.finish(None, "all of it").await;
    make_arc(&on_arc, &all, None).await;
    let search = || {
        let ask = json!({ "words": "heron", "project": on_mac.project });
        on_arc.call(agent_of(&view), "agents.search", ask)
    };

    let found = search().await.unwrap();
    assert_eq!(found[0]["thread"], json!(task), "{found}");
    to_mac.away.store(true, SeqCst);
    let refused = search().await.unwrap_err();
    assert_eq!(refused, banda_kernel::machine_away());
}

/// An Arc of another Project reads no Task that carries an Arc's
/// conversation (#3418): a fork of an Arc's Task, a fork of that fork,
/// nor a side chat beside it, opened before it was an Arc too, nor that
/// Task turned back, and a fork still
/// after its source is deleted; a Task forked from one that is no Arc's it
/// reads.
#[tokio::test]
async fn an_arc_reads_no_task_that_carries_another_arcs_conversation() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let reads = agent_of(&view);
    let (theirs, first) = work.finish(None, "remember secrets").await;
    // A side chat opened before the Task is an Arc carries what is said
    // beside it after.
    let beside = work.side_chat(&theirs).await.unwrap();
    make_arc(&work, &theirs, Some(vec![home.project])).await;
    let fork = |turn: TurnId| {
        let fork = work.call(work.person(), "agents.fork", json!({ "turn": turn }));
        async { fork.await.unwrap()["thread"].clone() }
    };
    let forked = fork(first.turns[0].id).await;
    let (_, more) = work.finish(Some(&forked), "remember more").await;
    let forked_again = fork(more.turns.last().unwrap().id).await;
    let (to, there) = (&home, work.project);
    let refuses = move |task: Value| async move {
        let refused = forbidden(read_across(to, reads, &task, there, json!({})).await);
        assert!(refused.starts_with("An Arc's Task"), "{task}: {refused}");
    };
    for task in [&forked, &forked_again, &beside] {
        refuses(task.clone()).await;
    }
    let back = json!({ "task": theirs, "arc": false });
    (arc_asked(&work, work.person(), work.project, back).await).unwrap();
    refuses(theirs.clone()).await;
    let person = work.person();
    work.archive(person, &theirs, true).await.unwrap();
    work.delete(person, &theirs).await.unwrap();
    refuses(forked.clone()).await;

    let (plain, view) = work.finish(None, "remember plain").await;
    let plain_fork = fork(view.turns[0].id).await;
    assert_ne!(plain_fork, plain);
    read_across(&home, reads, &plain_fork, work.project, json!({}))
        .await
        .unwrap();
}

/// A Task that carries an Arc's conversation is waited on from no other
/// Project (#3418): a wait kept from before it was so ends with its reply
/// left out, and one asked after is refused in the words `read` gives.
#[tokio::test]
async fn a_task_that_carries_an_arcs_conversation_is_waited_on_from_no_other_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let on = json!({ "task": b, "project": home.project });
    let wait = || work.call(agent_a, "agents.wait", on.clone());

    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));
    make_arc(&home, &b, None).await;
    home.finish(Some(&b), "count again").await;
    let told = work.until(&a, |v| !agent_reads(v).is_empty()).await;
    let news = agent_reads(&told).first().cloned();
    let news = news.expect("Banda's line is in the Task");
    assert!(news.contains("Banda leaves out what it replied"), "{news}");
    assert!(news.contains("forked from it or beside it"), "{news}");
    assert!(!news.contains("count again"), "{news}");

    let refused = wait().await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.contains("forked from it or beside it"));
}

/// Of a Task that carries an Arc's conversation, no Question is shown to
/// another Project (#3418): the window of the Arc that pointed at one
/// reads it until it is so, and then is refused in the words `read` gives.
#[tokio::test]
async fn a_question_of_a_task_that_carries_an_arcs_conversation_is_not_shown_across() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (home, _) = world.beside("Home").await;
    let (far, view) = home.finish(None, "hi there").await;
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (home.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = home.until(&far, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let (arc, agent) = world.at_work().await;
    let there = json!({ "task": far, "entry": question, "project": home.project });
    (world.call(agent, "agents.point", there.clone()).await).unwrap();
    let entry = world.thread(&arc).await.items.pop().unwrap().id;
    let read = || world.call(world.person(), "agents.pointed", json!({ "entry": entry }));
    read().await.unwrap();

    make_arc(&home, &far, None).await;
    let refused = read().await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.contains("forked from it or beside it"));
    // Nor is it pointed at again, as no window would show it.
    let pointed = world.call(agent, "agents.point", there).await.unwrap_err();
    assert_eq!(pointed, refused);
}

/// A copy of an Arc's conversation, as a fork of its Task, is in no card
/// another Project's Agent is shown (#3418); the Arc's own card stays,
/// for that Agent to `send` to it, and says no more than finds it
/// (#5083). Its Person is shown each, whole.
#[tokio::test]
async fn a_copy_of_an_arcs_conversation_is_in_no_other_projects_cards() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    // The main Arc, never turned back, is another Project's.
    let (other, _) = work.beside("Other").await;
    let (main, _) = other.finish(None, "all of it").await;
    make_arc(&other, &main, None).await;
    other.until(&main, |v| v.thread.main).await;
    let (_, va) = work.finish(None, "hello").await;
    let (plain, _) = home.finish(None, "good day").await;
    let (theirs, first) = home.finish(None, "remember secrets").await;
    make_arc(&home, &theirs, None).await;
    let fork = json!({ "turn": first.turns[0].id });
    let forked = home.call(home.person(), "agents.fork", fork).await.unwrap();
    let forked = forked["thread"].clone();
    // Both of Home's keep a Plan, wait on a pull request and ask.
    for task in [&plain, &theirs] {
        let its = Participant::Agent(home.listed(task).await.agent);
        let steps = json!([
            { "text": "Build the engine", "state": "in_progress" },
            { "text": "Show it", "state": "waits", "needs": "Look at it" },
            { "text": "Open the PR", "state": "pending" },
        ]);
        let plan = json!({ "steps": steps });
        home.call(its, "agents.plan", plan).await.unwrap();
        let pull = "https://github.com/acme/app/pull/7";
        let wait = json!({ "subject": pull, "thread": task, "waits": true, "label": "#7" });
        home.call(home.person(), "pulls.say", wait).await.unwrap();
        home.until_waits(task, 1).await;
        home.asks(task, "Ship it?").await;
    }
    // The plain one waits on the fork too, whose title its card names.
    let its = Participant::Agent(home.listed(&plain).await.agent);
    let on = json!({ "task": forked });
    home.call(its, "agents.wait", on).await.unwrap();
    let on_fork = home.until_waits(&plain, 2).await.waits[1].label.clone();
    let work = &work;
    // Home's cards, as another Project is shown them.
    let of_home = &json!(home.project);
    let cards = move |who| async move {
        let scope = json!({ "scope": "person" });
        let listed = work.call(who, "agents.tasks", scope).await.unwrap();
        let cards = listed["elsewhere"].as_array().cloned().unwrap_or_default();
        (cards.into_iter())
            .filter(|card| card["project"] == *of_home)
            .map(|card| (card["task"].clone(), card))
            .collect::<HashMap<_, _>>()
    };
    let theirs_named = home.listed(&theirs).await.thread.title;
    // What a card says beyond what finds its Task.
    let more = ["plan", "now", "next", "needs", "waits_on", "asks", "turn"];
    let whole = |card: &Value| more.iter().all(|line| card.get(line).is_some());

    let shown = cards(agent_of(&va)).await;
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(whole(&shown[&plain]), "{shown:?}");
    let on = json!(["#7", "a Task of another Project"]);
    assert_eq!(shown[&plain]["waits_on"], on, "{shown:?}");
    let found = |card: &Value| {
        assert!(more.iter().all(|line| card.get(line).is_none()), "{card}");
        assert_eq!(card["title"], theirs_named, "{card}");
        assert_eq!(card["stands"]["calls"], "asking", "{card}");
    };
    found(&shown[&theirs]);
    // Turned back, it keeps its card, and its fork stays out.
    let back = json!({ "task": theirs, "arc": false });
    arc_asked(&home, home.person(), home.project, back)
        .await
        .unwrap();
    let shown = cards(agent_of(&va)).await;
    assert_eq!(shown.len(), 2, "{shown:?}");
    found(&shown[&theirs]);
    let shown = cards(work.person()).await;
    assert!(shown.contains_key(&forked), "{shown:?}");
    for one in [&plain, &theirs] {
        assert!(whole(&shown[one]), "{shown:?}");
    }
    assert_eq!(shown[&plain]["waits_on"], json!(["#7", on_fork]));
    // An Agent of its own Project reads it whole too.
    let one = json!({ "short": true, "task": theirs });
    let listed = home.call(its, "agents.tasks", one).await.unwrap();
    assert!(whole(&listed["cards"][0]), "{listed}");
}

/// An Arc reads a Task of its Person's other machine, asked there (ADR
/// 0207, decision 1); with that machine away, it is told so.
#[tokio::test]
async fn an_arc_reads_a_task_on_its_persons_other_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (task, _) = on_mac.finish(None, "the word is heron").await;
    let (all, view) = on_arc.finish(None, "all of it").await;
    make_arc(&on_arc, &all, None).await;
    let read = || read_across(&on_arc, agent_of(&view), &task, on_mac.project, json!({}));

    let page = read().await.unwrap();
    assert_eq!(page["entries"][0]["body"]["text"], "the word is heron");
    to_mac.away.store(true, SeqCst);
    let refused = read().await.unwrap_err();
    assert_eq!(refused, banda_kernel::machine_away());
}

/// Who started `task` of `world`, as its first fact says.
async fn started_by(world: &World, task: &Value) -> Participant {
    let filter = EventFilter {
        module: Some("agents".to_owned()),
        subject: task.as_str().map(str::to_owned),
        kinds: Some(vec!["thread.started".to_owned()]),
    };
    let project = world.kernel.project(world.project).await.unwrap();
    let events = project.events_after(0, filter, usize::MAX).await.unwrap();
    events.first().expect("the Task started").author
}

/// An Arc starts a Task in another Project it hears, on a Harness it
/// names (#4670): there it is the Arc's Person's, its child, and its
/// answer comes back once. No other Agent starts one, nor on a Harness
/// that machine has not, nor with a Task named too; nor where that
/// Project's Person holds the Arc's words by name, or has not trusted it:
/// none of them leaves a Task there.
#[tokio::test]
async fn an_arc_starts_a_task_in_another_project_and_hears_its_answer_once() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "work's").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let reads = agent_of(&view);
    let request = |who, harness: &str, command| {
        let params = json!({ "project": work.project, "harness": harness, "text": "count" });
        home.kernel.call(
            who,
            "agents.send",
            Some(home.project),
            Some(command),
            params,
        )
    };
    let start = |who, harness: &str| request(who, harness, CommandId::new());
    let turns = home.until(&arc, |v| !v.turns.is_empty()).await;
    let turns = home
        .until(&arc, settled(turns.turns.len()))
        .await
        .turns
        .len();

    let command = CommandId::new();
    let sent = request(reads, "fake", command).await.unwrap();
    // Replaying the same command must not launch another investigation.
    assert_eq!(request(reads, "fake", command).await.unwrap(), sent);
    assert_eq!(work.threads().await.threads.len(), 1);
    let task = sent["task"].clone();
    work.until(&task, settled(1)).await;
    let listed = work.listed(&task).await;
    assert_eq!(json!(listed.parent), arc, "the Arc's Task started it");
    assert_eq!(listed.thread.harness, "fake");
    assert_eq!(started_by(&work, &task).await, work.person());
    home.until(&arc, settled(turns + 1)).await;
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(home.posted_answers(&arc).await), 1);

    let there = work.threads().await.threads.len();
    let (_, other) = home.finish(None, "no Arc").await;
    let refused = forbidden(start(agent_of(&other), "fake").await);
    assert!(refused.starts_with("Only an Arc starts"), "{refused}");
    let none = start(reads, "nobody").await.unwrap_err();
    assert_eq!(none.code, Code::Invalid, "{none:?}");
    let both = json!({ "project": work.project, "task": task, "harness": "fake", "text": "x" });
    let both = home.call(reads, "agents.send", both).await.unwrap_err();
    assert_eq!(both.code, Code::Invalid, "{both:?}");

    let said = |says: Value| {
        let said = json!({ "project": home.project, "says": says });
        work.call(work.person(), "agents.set_inbound", said)
    };
    said(json!("hold")).await.unwrap();
    let refused = forbidden(start(reads, "fake").await);
    assert!(refused.contains("starts no Task for yours"), "{refused}");
    said(Value::Null).await.unwrap();
    let trust = |trusted| {
        let trust = json!({ "project": work.project, "trusted": trusted });
        work.call_in(None, work.person(), "projects.trust", trust)
    };
    trust(false).await.unwrap();
    let refused = forbidden(start(reads, "fake").await);
    assert!(
        refused.starts_with("That Project is not trusted"),
        "{refused}"
    );
    trust(true).await.unwrap();
    assert_eq!(
        work.threads().await.threads.len(),
        there,
        "none started there"
    );
}

/// An Arc starts a Task on its Person's other machine (#4670), whose
/// answer comes back once. With that machine away, or its Banda older,
/// none starts, and nothing waits to go: the Arc is told so at once. Of
/// that machine, what comes not carried from another Project's engine,
/// or names a Task there is, starts none.
#[tokio::test]
async fn an_arc_starts_a_task_on_its_persons_other_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (all, view) = on_arc.finish(None, "all of it").await;
    make_arc(&on_arc, &all, None).await;
    let reads = agent_of(&view);
    let start = || {
        let params = json!({ "project": on_mac.project, "harness": "fake", "text": "count" });
        on_arc.call(reads, "agents.send", params)
    };
    let turns = on_arc.until(&all, |v| !v.turns.is_empty()).await;
    let turns = on_arc
        .until(&all, settled(turns.turns.len()))
        .await
        .turns
        .len();

    let sent = start().await.unwrap();
    let task = sent["task"].clone();
    on_mac.until(&task, settled(1)).await;
    assert_eq!(json!(on_mac.listed(&task).await.parent), all);
    assert_eq!(started_by(&on_mac, &task).await, on_mac.person());
    // Its Person's Arc hears all: what came of that Task wakes it too.
    let after = |v: &ThreadView| v.turns.len() > turns && settled(v.turns.len())(v);
    on_arc.until(&all, after).await;
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(on_arc.posted_answers(&all).await), 1);

    let there = on_mac.threads().await.threads.len();
    to_mac.away.store(true, SeqCst);
    let refused = start().await.unwrap_err();
    assert!(refused.message.contains("not reachable now"), "{refused:?}");
    to_mac.away.store(false, SeqCst);
    to_mac.older.store(true, SeqCst);
    let refused = start().await.unwrap_err();
    assert!(refused.message.contains("is older"), "{refused:?}");
    to_mac.older.store(false, SeqCst);

    // Asked of that machine straight: not carried, and over a Task there.
    let asked = |thread: &Value| {
        json!({
            "thread": thread,
            "text": "count",
            "asker": {
                "place": { "project": on_arc.project, "thread": all },
                "project_name": "Arc's",
                "title": "all of it",
            },
            "trusted": true,
            "start": { "harness": "fake" },
        })
    };
    let straight = on_mac.call(
        reads,
        "agents.asked",
        asked(&json!(banda_agents::model::ThreadId::new())),
    );
    forbidden(straight.await);
    let road = Road {
        to: Arc::downgrade(&on_mac.kernel),
        owner: on_arc.owner,
        as_device: banda_kernel::DeviceId::new(),
        switches: Switches::default(),
        name: "arc",
    };
    let Participant::Agent(author) = reads else {
        unreachable!("an Arc's Agent")
    };
    // As another machine says it: an Agent of the owner's own Task.
    let carried: banda_kernel::Carried =
        serde_json::from_value(json!({ "from": on_arc.project, "author": author })).unwrap();
    let over = road.door(
        "agents.asked",
        Some(on_mac.project),
        Some(CommandId::new()),
        carried,
        asked(&task),
    );
    assert_eq!(over.await.unwrap_err().code, Code::Conflict);
    assert_eq!(
        on_mac.threads().await.threads.len(),
        there,
        "none started there"
    );
    assert_eq!(on_mac.until(&task, settled(1)).await.turns.len(), 1);
}
