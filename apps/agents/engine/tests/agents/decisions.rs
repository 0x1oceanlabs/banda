use super::*;
#[cfg(unix)]
use banda_agents::model::{Field, Input};

/// An Agent asks its Person to move Tasks to another account (#2866):
/// any of its Project (#3449), each to another account of its Harness.
/// One Question in its Task; the Person's yes moves those still ticked,
/// as `switch` does, and the Agent is told as their message.
#[cfg(unix)]
#[tokio::test]
async fn an_agent_asks_to_move_tasks_and_its_persons_yes_moves_those_ticked() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let accounts = claude_accounts_of(&cli, &["claude-a", "claude-b", "claude-c"], Some("claude"));
    let world = World::new_on(root.path(), accounts, "claude-a").await;
    let (lead, view) = world.finish(None, "lead the track").await;
    let agent = agent_of(&view);
    let child = world.write(agent, None, "look around").await.unwrap()["task"].clone();
    let (theirs, _) = world.finish(None, "another of the Person's").await;
    let ask = |who, tasks: Value, harness: &str| {
        let params = json!({ "tasks": tasks, "harness": harness, "why": "claude-a is at 92%" });
        world.call(who, "agents.ask_switch", params)
    };

    // Only an Agent asks, only for a Task of its Project, and only to
    // another account of the Harness they run on.
    assert!(
        ask(world.person(), json!([lead]), "claude-b")
            .await
            .is_err()
    );
    let (home, _) = world.beside("Home").await;
    let (far, _) = home.finish(None, "hi there").await;
    let elsewhere = ask(agent, json!([far]), "claude-b").await.unwrap_err();
    assert!(
        elsewhere.message.starts_with("Your Project has no Task"),
        "{}",
        elsewhere.message
    );
    assert!(ask(agent, json!([lead]), "other").await.is_err());
    assert!(ask(agent, json!([lead]), "claude-a").await.is_err());
    assert!(ask(agent, json!([]), "claude-b").await.is_err());
    assert!(ask(agent, json!([lead, lead]), "claude-b").await.is_err());
    assert!(ask(agent, json!([lead]), "gone").await.is_err());
    let params = json!({ "thread": child, "harness": "claude-b" });
    let moved = world.call(agent, "agents.switch", params).await;
    assert!(moved.is_err(), "an Agent still moves none itself");

    let tasks = json!([lead, child, theirs]);
    ask(agent, tasks, "claude-b").await.unwrap();
    let view = world.until(&lead, |v| move_asked(v).is_some()).await;
    let (item, title, form, note) = move_asked(&view).unwrap();
    assert_eq!(title, "Move 3 Tasks from claude-a to claude-b?");
    assert_eq!(note.as_deref(), Some("claude-a is at 92%"));
    let Input::Choices {
        choices, default, ..
    } = &form[0].input
    else {
        panic!("a row for each Task");
    };
    assert_eq!(choices.len(), 3);
    assert_eq!(default.len(), 3, "each ticked");
    assert_eq!(world.listed(&lead).await.asking.len(), 1, "its Task asks");
    // Nothing moved yet, and its Agent does not answer it.
    assert_eq!(world.thread(&child).await.thread.harness, "claude-a");
    let yes = |item: ItemId, tasks: Value| json!({ "item": item, "choice": "move", "values": { "tasks": tasks } });
    let by_agent = world.call(agent, "agents.answer", yes(item, json!([child])));
    assert!(by_agent.await.is_err(), "only a Person answers");

    // The Person unticks their lead's own Task: the child moves, and the
    // Task the Agent did not start.
    let both = yes(item, json!([child, theirs]));
    (world.call(world.person(), "agents.answer", both).await).unwrap();
    assert_eq!(world.thread(&child).await.thread.harness, "claude-b");
    assert_eq!(world.thread(&theirs).await.thread.harness, "claude-b");
    assert_eq!(world.thread(&lead).await.thread.harness, "claude-a");
    let told = |v: &ThreadView| {
        texts(v).iter().any(|t| {
            t.starts_with("message: Your Person moved to claude-b: \"look around\", \"another of the Person's\".")
                && t.ends_with("They kept where they were: \"lead the track\".")
        })
    };
    world.until(&lead, told).await;

    // Asked again, and the Person says no: nothing moves, and the Agent
    // is told so.
    ask(agent, json!([lead]), "claude-b").await.unwrap();
    let view = world.until(&lead, |v| move_asked(v).is_some()).await;
    let (again, ..) = move_asked(&view).unwrap();
    world.answer(again, "no").await;
    let said_no = |v: &ThreadView| {
        let no = "message: Your Person said no: the Tasks stay where they are.";
        texts(v).iter().any(|t| t == no)
    };
    let view = world.until(&lead, said_no).await;
    let named: Vec<_> = (answers_told(&view).iter()).map(|(_, of)| *of).collect();
    assert_eq!(
        named,
        [again],
        "a no says only the answer, a yes what moved"
    );
    assert_eq!(world.thread(&lead).await.thread.harness, "claude-a");

    // Their Person moved the Task by hand while the Question waited: a yes
    // to it moves it no more.
    ask(agent, json!([lead]), "claude-b").await.unwrap();
    let view = world.until(&lead, |v| move_asked(v).is_some()).await;
    let (late, ..) = move_asked(&view).unwrap();
    let by_hand = json!({ "thread": lead, "harness": "claude-c" });
    (world.call(world.person(), "agents.switch", by_hand).await).unwrap();
    let late = yes(late, json!([lead]));
    (world.call(world.person(), "agents.answer", late).await).unwrap();
    let stayed = |v: &ThreadView| {
        texts(v)
            .iter()
            .any(|t| t.contains("did not move: \"lead the track\"."))
    };
    world.until(&lead, stayed).await;
    assert_eq!(world.thread(&lead).await.thread.harness, "claude-c");
}

/// What tells a Task's Agent an answer names the Question it answers
/// (#3439): its copy in a fork names the fork's copy, and one its Person
/// changed while it waited is their own words, and names none.
#[tokio::test]
async fn what_tells_an_answer_names_its_question_until_its_person_changes_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let asked = |title: &str| json!({ "title": title, "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
    let answer =
        |item: ItemId| json!({ "item": item, "choice": "accept", "values": { "answer": "1" } });
    let (task, view) = world.finish(None, "hi there").await;
    (world
        .call(agent_of(&view), "agents.ask", asked("Which layout?"))
        .await)
        .unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();
    (world
        .call(world.person(), "agents.answer", answer(item))
        .await)
        .unwrap();
    let told =
        |v: &ThreadView| v.turns.len() == 2 && v.turns.iter().all(|t| t.state == TurnState::Done);
    let view = world.until(&task, told).await;
    let says = "Your Person answered \"Which layout?\": Two plans.";
    assert_eq!(answers_told(&view), [(says.to_owned(), item)]);
    // A turn whose reply its Agent names, so a fork may start there.
    let (_, view) = world.finish(Some(&task), "remember apples").await;
    let fork = json!({ "turn": view.turns[2].id });
    let forked = (world.call(world.person(), "agents.fork", fork).await).unwrap();
    let copy = world.thread(&forked["thread"]).await;
    let its = |item: &&Item| matches!(item.body, Body::Question { .. });
    let question = copy.items.iter().find(its).unwrap().id;
    assert_ne!(question, item);
    assert_eq!(answers_told(&copy), [(says.to_owned(), question)]);

    // It waits behind the turn that runs, and its Person changes it.
    let (busy, agent) = world.at_work().await;
    (world
        .call(agent, "agents.ask", asked("Which colour?"))
        .await)
        .unwrap();
    let view = world.until(&busy, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();
    (world
        .call(world.person(), "agents.answer", answer(item))
        .await)
        .unwrap();
    let view = world.until(&busy, |v| !answers_told(v).is_empty()).await;
    let turn = view.turns.last().unwrap();
    assert_eq!(turn.state, TurnState::Queued);
    let changed = json!({ "turn": turn.id, "text": "Neither, a slider" });
    (world.call(world.person(), "agents.edit", changed).await).unwrap();
    let view = world.thread(&busy).await;
    assert!(texts(&view).contains(&"message: Neither, a slider".to_owned()));
    assert!(answers_told(&view).is_empty());
}

/// A Task points at another's Question in its own turn (#3493): an entry
/// of its Agent's that names it by its ids alone, and says it in a line a
/// window from before reads instead. Only a Question that waits, of
/// another Task, is pointed at.
#[tokio::test]
async fn a_task_points_at_another_tasks_question_by_its_ids_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let asked = json!({ "title": "Which layout?", "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
    let (task, view) = world.finish(None, "hi there").await;
    world.rename(&task, Some("Pricing")).await.unwrap();
    let asker = agent_of(&view);
    (world.call(asker, "agents.ask", asked).await).unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let (arc, agent) = world.at_work().await;
    let point = |who, entry: Value| {
        world.call(who, "agents.point", json!({ "task": task, "entry": entry }))
    };

    let said = point(agent, json!(question)).await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Your Person sees that Question here")
    );
    let view = world.thread(&arc).await;
    let item = view.items.last().unwrap();
    assert_eq!(item.author, agent);
    let Body::Message { text, points, .. } = &item.body else {
        panic!("a message")
    };
    assert_eq!(text, "Pricing asks you a Question: answer it there.");
    let points = json!(points.as_deref().unwrap());
    assert_eq!(
        (&points["task"], &points["item"]),
        (&task, &json!(question))
    );
    assert!(points["project"].is_string());

    // Its own Question shows in its own Task; an entry that is no Question
    // and one answered are refused, and nothing more is written.
    let own = point(asker, json!(question)).await.unwrap_err();
    assert!(own.message.contains("Your own Question"), "{own:?}");
    let reply = view_of_reply(&world.thread(&task).await);
    let not = point(agent, json!(reply)).await.unwrap_err();
    assert!(not.message.contains("no Question"), "{not:?}");
    let answer = json!({ "item": question, "choice": "accept", "values": { "answer": "1" } });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    let ended = point(agent, json!(question)).await.unwrap_err();
    assert!(ended.message.contains("no longer asked"), "{ended:?}");
    let pointed = |v: &ThreadView| {
        (v.items.iter())
            .filter(|item| {
                matches!(
                    &item.body,
                    Body::Message {
                        points: Some(_),
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(pointed(&world.thread(&arc).await), 1);

    // One of another Project of this machine says its Task's title, as
    // `tasks` reads it, and is drawn in place as this one's.
    let (home, _) = world.beside("Home").await;
    let (far, view) = home.finish(None, "hi there").await;
    home.rename(&far, Some("Release")).await.unwrap();
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (home.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = home.until(&far, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let there = json!({ "task": far, "entry": question, "project": home.project });
    let said = world.call(agent, "agents.point", there).await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .contains("answers it here or in its Task")
    );
    let item = world.thread(&arc).await.items.pop().unwrap();
    let Body::Message { text, .. } = &item.body else {
        panic!("a message")
    };
    assert_eq!(text, "Release asks you a Question: answer it there.");
}

/// A Task's card names its first Question asked with `ask` as `asks`, apart
/// from `stands.by`, its first of any kind: a Harness's own, asked first,
/// is none to point at (#4488).
#[tokio::test]
async fn a_tasks_card_names_the_question_it_asked_with_ask() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "ask before you check").await;
    let task = sent["task"].clone();
    let is_question = |item: &Item| matches!(item.body, Body::Question { .. });
    let view = world
        .until(&task, |v| v.items.iter().any(is_question))
        .await;
    let harness = view.items.iter().find(|item| is_question(item)).unwrap().id;
    let card = || {
        let one = json!({ "short": true, "task": task });
        world.call(world.person(), "agents.tasks", one)
    };
    let first = card().await.unwrap()["cards"][0].clone();
    assert_eq!(first["stands"]["by"], json!(harness));
    assert!(first.get("asks").is_none(), "{first}");

    let asked = json!({ "title": "Which layout?", "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
    (world.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let both = card().await.unwrap()["cards"][0].clone();
    assert_eq!(both["stands"]["by"], json!(harness), "{both}");
    assert_eq!(both["asks"], json!(question), "{both}");
}

/// A window counts the Questions an Arc pointed at before the first page
/// it holds (#4102): `pointing` names the pointers of its latest whose
/// Question waits, the latest first, each as `pointed` reads it, here or
/// in another Project, for the Person the Task works for alone.
#[tokio::test]
async fn a_task_says_which_of_its_pointers_wait() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "hi there").await;
    world.rename(&task, Some("Pricing")).await.unwrap();
    let asker = agent_of(&view);
    let mut questions = Vec::new();
    for title in ["Which layout?", "Which colour?"] {
        let asked = json!({ "title": title, "about": "Both are built.", "choices": [{ "name": "One" }, { "name": "Other" }] });
        (world.call(asker, "agents.ask", asked).await).unwrap();
        let view = (world.until(&task, |v| {
            own_asked(v).is_some_and(|(_, said, ..)| said == title)
        }))
        .await;
        questions.push(own_asked(&view).unwrap().0);
    }
    let (home, _) = world.beside("Home").await;
    let (far, view) = home.finish(None, "hi there").await;
    home.rename(&far, Some("Release")).await.unwrap();
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (home.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = home.until(&far, |v| own_asked(v).is_some()).await;
    let (shipping, ..) = own_asked(&view).unwrap();
    let (arc, agent) = world.at_work().await;
    for question in &questions {
        let point = json!({ "task": task, "entry": question });
        (world.call(agent, "agents.point", point).await).unwrap();
    }
    let there = json!({ "task": far, "entry": shipping, "project": home.project });
    (world.call(agent, "agents.point", there).await).unwrap();
    let answer = json!({ "item": questions[0], "choice": "accept", "values": { "answer": "1" } });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();

    let pointing = |who| world.call(who, "agents.pointing", json!({ "task": arc }));
    let waiting = pointing(world.person()).await.unwrap();
    let waiting = waiting.as_array().unwrap();
    let said: Vec<_> = (waiting.iter())
        .map(|one| {
            let pointed = &one["pointed"];
            (
                pointed["title"].as_str().unwrap(),
                pointed["question"]["body"]["title"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [("Release", "Ship it?"), ("Pricing", "Which colour?")]
    );
    assert_eq!(waiting[0]["project"], json!(home.project));
    let entries: Vec<_> = world
        .thread(&arc)
        .await
        .items
        .iter()
        .map(|item| json!(item.id))
        .collect();
    assert!(waiting.iter().all(|one| entries.contains(&one["entry"])));
    // Before the entry a window holds first, only the older pointers.
    let before = json!({ "thread": arc, "before": waiting[0]["entry"] });
    let older = world
        .call(world.person(), "agents.pointing", before)
        .await
        .unwrap();
    let older = older.as_array().unwrap();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0]["entry"], waiting[1]["entry"]);

    // Another Person reads none of it.
    let stranger = Participant::Person(PersonId::new());
    let refused = pointing(stranger).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
}

/// A window reads a Question of another machine's Task where an Agent
/// pointed at it (#4091), through its own engine, which asks it there as
/// the Agent that pointed: by the entry that points alone, and only a
/// Question asked with `ask`. Answered, it reads answered, and an answer
/// again is refused in a plain word. A Project whose Person holds this one
/// out by name answers no more.
#[tokio::test]
async fn a_pointed_question_of_another_machine_is_read_where_it_is() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (far, view) = on_mac.finish(None, "hi there").await;
    on_mac.rename(&far, Some("Release")).await.unwrap();
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (on_mac.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = on_mac.until(&far, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let reply = view_of_reply(&view);
    let (arc_task, agent) = on_arc.at_work().await;
    let there = json!({ "task": far, "entry": question, "project": on_mac.project });
    (on_arc.call(agent, "agents.point", there).await).unwrap();
    let entry = on_arc.thread(&arc_task).await.items.pop().unwrap().id;
    let person = on_arc.person();
    let read = |params: Value| on_arc.call(person, "agents.pointed", params);

    let pointed = read(json!({ "entry": entry })).await.unwrap();
    assert_eq!(pointed["title"], "Release", "{pointed}");
    assert!(pointed["machine"].is_string(), "{pointed}");
    assert_eq!(pointed["question"]["id"], json!(question));
    assert_eq!(pointed["question"]["body"]["state"], "open");
    // Only an entry that points is read so, and a Question named by hand
    // is not: that comes only carried, from another Project.
    let not = read(json!({ "entry": reply })).await.unwrap_err();
    assert_eq!(not.code, Code::NotFound, "{not:?}");
    let by_hand = read(json!({ "entry": question, "task": far })).await;
    assert_eq!(by_hand.unwrap_err().code, Code::Invalid);

    let answer = json!({ "item": question, "choice": "accept", "values": { "answer": "1" } });
    (on_mac
        .call(on_mac.person(), "agents.answer", answer.clone())
        .await)
        .unwrap();
    let pointed = read(json!({ "entry": entry })).await.unwrap();
    assert_eq!(pointed["question"]["body"]["state"], "answered");
    // What they chose comes with it, for the card to say.
    assert_eq!(
        pointed["question"]["body"]["values"]["answer"], "1",
        "{pointed}"
    );
    let again = on_mac.call(on_mac.person(), "agents.answer", answer).await;
    assert!(again.unwrap_err().message.contains("has its answer"));

    let refuse = json!({ "project": on_arc.project, "says": "refuse" });
    (on_mac
        .call(on_mac.person(), "agents.set_inbound", refuse)
        .await)
        .unwrap();
    let out = read(json!({ "entry": entry })).await.unwrap_err();
    assert_eq!(out.code, Code::Forbidden, "{out:?}");
    // From a Project not trusted, none is read.
    let said = json!({ "project": on_arc.project, "says": null });
    (on_mac
        .call(on_mac.person(), "agents.set_inbound", said)
        .await)
        .unwrap();
    read(json!({ "entry": entry })).await.unwrap();
    let trust = json!({ "project": on_arc.project, "trusted": false });
    (on_arc.call_in(None, person, "projects.trust", trust).await).unwrap();
    let untrusted = read(json!({ "entry": entry })).await.unwrap_err();
    assert_eq!(untrusted.code, Code::Forbidden, "{untrusted:?}");
}

/// A Question of another machine's Task an Arc points at says there when
/// it moves (#4096): answered, or taken back, the pointer's Thread hears
/// `pointed.moved` with that pointer's entry alone, once.
#[tokio::test]
async fn a_pointed_question_of_another_machine_says_when_it_moves() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (far, view) = on_mac.finish(None, "hi there").await;
    let asker = agent_of(&view);
    let ask = |title: &str| {
        let asked = json!({ "title": title, "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
        on_mac.call(asker, "agents.ask", asked)
    };
    let (arc_task, agent) = on_arc.at_work().await;
    let (on_arc, on_mac, far, arc_task) = (&on_arc, &on_mac, &far, &arc_task);
    // The watch is carried from arc's outbox: the Question moves once
    // mac keeps it.
    let data = mac
        .path()
        .join(".data/projects")
        .join(on_mac.project.to_string());
    let kept = move |entry: ItemId| {
        let sql = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        let kept = "SELECT COUNT(*) FROM agents_pointer_watches WHERE entry = ?1";
        sql.query_row(kept, rusqlite::params![entry], |row| row.get::<_, i64>(0))
            .unwrap()
            == 1
    };
    let kept = &kept;
    let point = |question: ItemId| async move {
        let there = json!({ "task": far, "entry": question, "project": on_mac.project });
        (on_arc.call(agent, "agents.point", there).await).unwrap();
        let entry = on_arc.thread(arc_task).await.items.pop().unwrap().id;
        let watched = async {
            while !kept(entry) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        (tokio::time::timeout(Duration::from_secs(30), watched).await)
            .expect("mac keeps the pointer's watch");
        entry
    };
    let moved = |count: usize| async move {
        let heard = async {
            loop {
                let moved = on_arc.events_of(arc_task, "pointed.moved").await;
                if moved.len() >= count {
                    return moved;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(30), heard)
            .await
            .expect("the pointer heard its Question moved")
    };

    ask("Ship it?").await.unwrap();
    let view = on_mac.until(far, |v| own_asked(v).is_some()).await;
    let (first, ..) = own_asked(&view).unwrap();
    let entry = point(first).await;
    assert!(on_arc.events_of(arc_task, "pointed.moved").await.is_empty());
    let answer = json!({ "item": first, "choice": "accept", "values": { "answer": "1" } });
    (on_mac.call(on_mac.person(), "agents.answer", answer).await).unwrap();
    assert_eq!(moved(1).await, vec![json!({ "entry": entry })]);

    ask("Tag it?").await.unwrap();
    let open = |v: &ThreadView| own_asked(v).filter(|(question, ..)| *question != first);
    let view = on_mac.until(far, |v| open(v).is_some()).await;
    let (second, ..) = open(&view).unwrap();
    let again = point(second).await;
    let named = json!({ "question": second, "why": "Tagged by hand." });
    (on_mac.call(asker, "agents.unask", named).await).unwrap();
    let moved = moved(2).await;
    assert_eq!(moved[1], json!({ "entry": again }), "{moved:?}");
    // Each was told once.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(on_arc.events_of(arc_task, "pointed.moved").await.len(), 2);
}

/// Roma, 2026-12-21 (#4673): an Arc that pointed its Person at a Task's
/// Question hears, with no `wait` of its Agent's, how the turn that took
/// their answer ended, once: two Arcs each, here and in another Project,
/// and each answer of one Task by itself, one its Person edited too. Not
/// at the end of the turn that ran as they answered, nor of an answer
/// taken back; and a Task that is no Arc hears nothing.
#[tokio::test]
async fn arcs_that_pointed_at_a_question_each_hear_once_what_came_of_its_answer() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (home, _) = world.beside("Home").await;
    let (task, _) = world.at_work().await;
    let (here, there) = (world.arc_at_work().await, home.arc_at_work().await);
    let none = world.arc_at_work().await;
    let (plain, _) = world.at_work().await;
    let layout = world.asks(&task, "Which layout?").await;
    let colour = world.asks(&task, "Which colour?").await;
    let taken = world.asks(&task, "Which name?").await;
    world.points_at(&world, &here, &task, layout).await;
    world.points_at(&world, &here, &task, colour).await;
    home.points_at(&world, &there, &task, layout).await;
    world.points_at(&world, &none, &task, taken).await;
    world.points_at(&world, &plain, &task, layout).await;
    world.keeps_pointers(root.path(), 4).await;

    let mut turns = Vec::new();
    for question in [layout, colour, taken] {
        world.answers(question).await;
        let view = world
            .until(&task, |v| v.turns.len() == 2 + turns.len())
            .await;
        turns.push(json!(view.turns.last().unwrap().id));
    }
    let person = world.person();
    let edited = json!({ "turn": turns[0], "text": "Neither, a slider" });
    (world.call(person, "agents.edit", edited).await).unwrap();
    world.on_turn("agents.withdraw", &turns[2]).await.unwrap();
    // No wait of the Arc's own, which would quiet what it says.
    assert_eq!(waits_on(&world.listed(&here).await), 0);

    // The turn that ran as they answered ends: it took no answer.
    let ran = json!(world.thread(&task).await.turns[0].id);
    world.on_turn("agents.stop", &ran).await.unwrap();
    world.until(&task, |v| !ongoing(v, &ran)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(world.followed(&here, 0).await.is_empty());
    assert!(home.followed(&there, 0).await.is_empty());

    let resume = json!({ "thread": task });
    (world.call(person, "agents.resume", resume).await).unwrap();
    let ended = |v: &ThreadView| !ongoing(v, &turns[0]) && !ongoing(v, &turns[1]);
    world.until(&task, ended).await;
    world.followed(&here, 2).await;
    home.followed(&there, 1).await;
    // Another turn of it is no news of an answer.
    world.finish(Some(&task), "count").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let news = world.followed(&here, 2).await;
    assert_eq!(news.len(), 2, "{news:?}");
    assert!(news[0].contains("slider"), "{news:?}");
    assert_eq!(home.followed(&there, 1).await.len(), 1);
    assert!(world.followed(&none, 0).await.is_empty());
    assert!(world.followed(&plain, 0).await.is_empty());
    world.keeps_pointers(root.path(), 1).await;
}

/// The same of a Task of another machine (#4673): told once where its
/// Agent waits on that Task too, with what it meant to do; and nothing of
/// a Question closed unanswered.
#[tokio::test]
async fn an_arc_hears_what_came_of_an_answer_on_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, _) = two_machines_with(arc.path(), mac.path(), named).await;
    let (far, view) = on_mac.finish(None, "hi there").await;
    let closed = on_mac.asks(&far, "Ship it?").await;
    let first = on_arc.arc_at_work().await;
    on_arc.points_at(&on_mac, &first, &far, closed).await;
    on_mac.keeps_pointers(mac.path(), 1).await;
    let why = json!({ "question": closed, "why": "Settled by hand." });
    (on_mac.call(agent_of(&view), "agents.unask", why).await).unwrap();
    on_mac.keeps_pointers(mac.path(), 0).await;

    let question = on_mac.asks(&far, "Tag it?").await;
    let (second, third) = (on_arc.arc_at_work().await, on_arc.arc_at_work().await);
    on_arc.points_at(&on_mac, &second, &far, question).await;
    on_arc.points_at(&on_mac, &third, &far, question).await;
    on_mac.keeps_pointers(mac.path(), 2).await;
    let agent = agent_of(&on_arc.thread(&third).await);
    let wait = json!({ "task": far, "project": on_mac.project, "to": "tell Roma which" });
    on_arc.call(agent, "agents.wait", wait).await.unwrap();
    on_mac.answers(question).await;
    let news = on_arc.followed(&second, 1).await;
    assert!(news[0].contains("Its last reply"), "{news:?}");
    let news = on_arc.followed(&third, 1).await;
    let meant = " You meant to: tell Roma which.";
    assert!(news[0].ends_with(meant), "{news:?}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(on_arc.followed(&second, 1).await.len(), 1);
    assert_eq!(on_arc.followed(&third, 1).await.len(), 1);
    assert!(on_arc.followed(&first, 0).await.is_empty());
}

/// The first reply of `view`'s Agent, by its entry.
fn view_of_reply(view: &ThreadView) -> ItemId {
    let agent = agent_of(view);
    let reply = |item: &&Item| item.author == agent && matches!(item.body, Body::Message { .. });
    view.items.iter().find(reply).unwrap().id
}

/// The open Question a Task asks that moves Tasks: its ID, title, form
/// and quiet line.
#[cfg(unix)]
fn move_asked(view: &ThreadView) -> Option<(ItemId, String, Vec<Field>, Option<String>)> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            title,
            form: Some(form),
            note,
            moves_to: Some(_),
            state: QuestionState::Open,
            ..
        } => Some((item.id, title.clone(), form.clone(), note.clone())),
        _ => None,
    })
}

/// An Agent asks its Person to decide with `ask` (ADR 0191): the Question
/// says what it is about, stays open past its turn, and the answer comes
/// to the Agent as its Person's message.
#[tokio::test]
async fn an_agent_asks_its_person_to_decide_and_the_question_outlives_its_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Build the pricing section").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let ask = |who, ask: Value| world.call(who, "agents.ask", ask);
    let choices = json!([
        { "name": "Two plans and a toggle", "note": "Ships Thursday", "pick": true },
        { "name": "Three columns", "preview": "| A | B |\n|---|---|\n| 1 | 2 |" },
    ]);
    let asked = |title: &str, about: &str, choices: &Value| json!({ "title": title, "about": about, "choices": choices });

    // What it is about is required, the answers are two to eight with one
    // pick at most, and a Person names the Task that asks.
    let refused = |asked: Value| async { ask(agent, asked).await.unwrap_err() };
    let none = refused(asked("Which layout?", "  ", &choices)).await;
    assert!(
        none.message.starts_with("Say what it is about"),
        "{}",
        none.message
    );
    let one = json!([{ "name": "Only this" }]);
    assert_eq!(
        refused(asked("Which layout?", "Two are built.", &one))
            .await
            .message,
        "Offer 2 to 8 answers."
    );
    let picks = json!([{ "name": "A", "pick": true }, { "name": "B", "pick": true }]);
    assert_eq!(
        refused(asked("Which layout?", "Two are built.", &picks))
            .await
            .message,
        "Only one answer is your pick."
    );
    let twice = json!([{ "name": "A" }, { "name": "A" }]);
    assert_eq!(
        refused(asked("Which layout?", "Two are built.", &twice))
            .await
            .message,
        "\"A\" is offered twice."
    );
    let unnamed = ask(
        world.person(),
        asked("Which layout?", "Two are built.", &choices),
    )
    .await
    .unwrap_err();
    assert_eq!(unnamed.message, "Name the Task that asks.");

    // Asked with no turn running: the Question is the Task's, with what it
    // is about, the pick as the form's default, and the Person's own
    // words beside the answers.
    let about = "Both layouts ran for a week.\n\n| | A | B |\n|---|---|---|\n| phone | 2.1 | 3.4 |";
    let told = ask(agent, asked(" Which layout goes live? ", about, &choices))
        .await
        .unwrap();
    assert!(told.as_str().unwrap().contains("End your turn now"));
    let view = world.until(&thread, |v| own_asked(v).is_some()).await;
    let (item, title, form, says) = own_asked(&view).unwrap();
    assert_eq!(title, "Which layout goes live?");
    assert_eq!(says.as_deref(), Some(about));
    let banda_agents::model::Input::Choice {
        choices: rows,
        default,
    } = &form[0].input
    else {
        panic!("one field of the answers");
    };
    assert_eq!(default.as_deref(), Some("1"), "the Agent's pick");
    assert_eq!(
        (rows[0].name.as_str(), rows[0].description.as_deref()),
        ("Two plans and a toggle", Some("Ships Thursday"))
    );
    assert!(
        rows[1]
            .preview
            .as_deref()
            .is_some_and(|p| p.starts_with("| A | B |"))
    );
    assert_eq!(form[0].other.as_deref(), Some("answer_custom"));
    assert_eq!(world.listed(&thread).await.asking.len(), 1, "its Task asks");

    // It outlives a turn that comes and goes: the Person writes, the Agent
    // answers, and the Question is open still. Its Agent answers none.
    let next = world.send(Some(&thread), "Hello again").await;
    let view = world
        .until(&thread, |v| {
            state(v, &next["turn"]) == Some(TurnState::Done)
        })
        .await;
    let open = own_asked(&view).map(|(open, ..)| open);
    assert_eq!(open, Some(item), "a turn's end closes none of these");
    let answer = |values: Value| json!({ "item": item, "choice": "accept", "values": values });
    let by_agent = world.call(agent, "agents.answer", answer(json!({ "answer": "1" })));
    assert!(by_agent.await.is_err(), "only a Person answers");

    // The Person answers in their own words, with no choice: the required
    // field is answered by the words that pair with it, and the Agent is
    // told, as their message, in a turn of its own.
    let words = json!({ "answer_custom": "B, but keep the old copy" });
    world
        .call(world.person(), "agents.answer", answer(words))
        .await
        .unwrap();
    let heard = |v: &ThreadView| {
        let says = "message: Your Person answered \"Which layout goes live?\" in their own words: B, but keep the old copy";
        texts(v).iter().any(|t| t == says)
    };
    let view = world.until(&thread, heard).await;
    let named: Vec<_> = (answers_told(&view).iter()).map(|(_, of)| *of).collect();
    assert_eq!(named, [item], "its message names its Question, no other");
    assert!(world.listed(&thread).await.asking.is_empty());

    // Asked again: own words that are blank answer nothing, and a skip
    // is told to the Agent too.
    ask(
        agent,
        asked("And the copy?", "The old copy fits A only.", &choices),
    )
    .await
    .unwrap();
    let view = world.until(&thread, |v| own_asked(v).is_some()).await;
    let (again, ..) = own_asked(&view).unwrap();
    let blank = json!({ "item": again, "choice": "accept", "values": { "answer_custom": "  " } });
    let none = world.call(world.person(), "agents.answer", blank).await;
    assert_eq!(none.unwrap_err().message, "It needs an answer.");
    let skip = json!({ "item": again, "choice": "decline" });
    world
        .call(world.person(), "agents.answer", skip)
        .await
        .unwrap();
    let skipped = |v: &ThreadView| {
        texts(v)
            .iter()
            .any(|t| t.starts_with("message: Your Person skipped \"And the copy?\""))
    };
    world.until(&thread, skipped).await;

    // While one waits no Harness does: another Task's Agent writes to the
    // Task, as its Person may. And an Agent's Question is its own Task's,
    // whatever Task it names.
    let (calm, view) = world.finish(None, "hi there").await;
    let asker = agent_of(&view);
    ask(asker, asked("Tea or coffee?", "Both are made.", &choices))
        .await
        .unwrap();
    let view = world.until(&calm, |v| own_asked(v).is_some()).await;
    let (waits, ..) = own_asked(&view).unwrap();
    let (other, writer) = world.at_work().await;
    world.write(writer, Some(&calm), "count").await.unwrap();
    let mut elsewhere = asked("Whose is it?", "It names another Task.", &choices);
    elsewhere["task"] = calm.clone();
    ask(writer, elsewhere).await.unwrap();
    let view = world.until(&other, |v| own_asked(v).is_some()).await;
    assert_eq!(own_asked(&view).unwrap().1, "Whose is it?");
    let view = world.until(&calm, |_| true).await;
    assert_eq!(own_asked(&view).unwrap().0, waits, "none was planted");
}

/// The Agent that asked takes its own Question back (#3492): it closes
/// unanswered, as its, with the why it gave (#4001), its Task calls its
/// Person no more and no turn opens. Nobody
/// else takes it, and one answered already is answered. Another Task's
/// Agent reads it with the answers it offers, before and after.
#[tokio::test]
async fn an_agent_takes_back_its_own_question_and_no_one_elses() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember apples").await;
    let (asker, turns) = (agent_of(&view), view.turns.len());
    let (_, other) = world.finish(None, "hi there").await;
    let leader = agent_of(&other);
    let ask = |who, title: &str| {
        let choices = json!([{ "name": "Two plans" }, { "name": "Three columns", "pick": true }]);
        let asked =
            json!({ "task": task, "title": title, "about": "Both are built.", "choices": choices });
        world.call(who, "agents.ask", asked)
    };
    let unask = |who, named: Value| world.call(who, "agents.unask", named);
    let open = || async { world.listed(&task).await.asking };
    let none = unask(asker, json!({})).await.unwrap_err();
    assert!(none.message.contains("no such Question open"), "{none:?}");

    ask(asker, "Which layout?").await.unwrap();
    let item = open().await[0].item;
    // Read by the Task that leads: the answers it offers, and the pick. By
    // its title: told of a skip, the Agent's turn asks a Question of its own.
    let read = |title: &'static str| {
        let page = world.call(leader, "agents.entries", json!({ "task": task }));
        async move {
            let page = page.await.unwrap();
            let entries = page["entries"].as_array().unwrap().clone();
            let says = |entry: &Value| entry["body"]["title"] == title;
            entries.into_iter().find(says).unwrap()["body"].clone()
        }
    };
    let said = read("Which layout?").await;
    assert_eq!(said["choices"], json!(["Two plans", "Three columns"]));
    assert_eq!(
        (&said["pick"], &said["about"], &said["state"]),
        (
            &json!("Three columns"),
            &json!("Both are built."),
            &json!("open")
        )
    );

    // Another Task's Agent names it in vain, and a Person skips it.
    let named = json!({ "question": item });
    assert!(unask(leader, named.clone()).await.is_err());
    assert!(unask(world.person(), named.clone()).await.is_err());
    assert_eq!(open().await.len(), 1);

    // Two open, it names one.
    ask(asker, "And the copy?").await.unwrap();
    let several = unask(asker, json!({})).await.unwrap_err();
    assert!(several.message.contains("2 Questions open"), "{several:?}");
    assert!(several.message.contains(&item.to_string()), "{several:?}");
    let told = unask(asker, named.clone()).await.unwrap();
    assert!(told.as_str().unwrap().contains("\"Which layout?\""));
    let left = open().await;
    assert_eq!((left.len(), left[0].title.as_str()), (1, "And the copy?"));
    assert!(unask(asker, named).await.is_err(), "taken back once");

    let why = "Roma chose it in another Task.";
    let long = json!({ "why": "x".repeat(201) });
    assert!(unask(asker, long).await.is_err(), "a why is one short line");
    unask(asker, json!({ "why": format!(" {why} ") }))
        .await
        .unwrap();
    assert!(open().await.is_empty());
    let view = world.until(&task, |_| true).await;
    assert_eq!(view.turns.len(), turns, "no turn opens");
    assert_eq!(read("And the copy?").await["state"], "closed");
    let closed = view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            title,
            closed_by,
            closed_why,
            ..
        } if title == "And the copy?" => Some((*closed_by, closed_why.as_deref())),
        _ => None,
    });
    assert_eq!(closed, Some((Some(asker), Some(why))));

    // One a Person asked for the Task is not its Agent's to take back.
    ask(world.person(), "Mine?").await.unwrap();
    let mine = open().await[0].item;
    assert!(unask(asker, json!({ "question": mine })).await.is_err());
    let skip = json!({ "item": mine, "choice": "decline" });
    (world.call(world.person(), "agents.answer", skip).await).unwrap();
    assert_eq!(read("Mine?").await["answer"], "skipped");

    // One the Person answered first stays answered.
    ask(asker, "And now?").await.unwrap();
    let now = open().await.into_iter().find(|one| one.title == "And now?");
    let third = now.unwrap().item;
    let values = json!({ "answer": "1", "answer_custom": "for a week" });
    let answer = json!({ "item": third, "choice": "accept", "values": values });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    assert!(unask(asker, json!({ "question": third })).await.is_err());
    let said = read("And now?").await;
    assert_eq!(
        (&said["state"], &said["answer"]),
        (
            &json!("answered"),
            &json!("Two plans. They added: for a week")
        )
    );
}

/// What a Person decided is read by another Task of the Project (#3445),
/// where it was asked: open, then answered, with the answer by its name,
/// the Person's own words, who answered and when; a fork's copy is its
/// source's while the source holds it.
#[tokio::test]
async fn another_task_reads_what_the_person_decided() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember apples").await;
    let choices = json!([{ "name": "Two plans", "pick": true }, { "name": "Three columns" }]);
    let asked = json!({ "title": "Which layout?", "about": "Both are built.", "choices": choices });
    (world.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();

    let (_, other) = world.finish(None, "hi there").await;
    let decisions = || async {
        let read = world.call(agent_of(&other), "agents.decisions", json!({}));
        read.await.unwrap()["decisions"].clone()
    };
    let open = decisions().await;
    assert_eq!(open.as_array().unwrap().len(), 1, "only what `ask` asked");
    let open = &open[0];
    assert_eq!(
        (&open["task"], &open["title"], &open["state"]),
        (&task, &json!("Which layout?"), &json!("open"))
    );
    assert!(open.get("about").is_none(), "{open}");
    assert_eq!(open["answers"], json!(["Two plans", "Three columns"]));
    assert_eq!(open["pick"], "Two plans");
    assert!(open.get("by").is_none() && open.get("answered").is_none());

    let values = json!({ "answer": "2", "answer_custom": "keep the old copy" });
    let answer = json!({ "item": item, "choice": "accept", "values": values });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    let answered = &decisions().await[0];
    assert_eq!(answered["state"], "answered");
    assert_eq!(answered["answer"], "Three columns");
    assert_eq!(answered["words"], "keep the old copy");
    assert_eq!(answered["by"], json!(world.person()));
    let (asked_at, answered_at) = (answered["asked"].as_i64(), answered["answered"].as_i64());
    assert!(asked_at.unwrap() <= answered_at.unwrap(), "{answered}");

    let told =
        |v: &ThreadView| v.turns.len() == 2 && v.turns.iter().all(|t| t.state == TurnState::Done);
    let view = world.until(&task, told).await;
    let fork = json!({ "turn": view.turns[0].id });
    let forked = (world.call(world.person(), "agents.fork", fork).await).unwrap();
    assert_eq!(decisions().await.as_array().unwrap().len(), 1, "once");
    // Its source gone back to before it asked, the fork's copy is the
    // decision; and so with its source deleted.
    let rewind = json!({ "turn": view.turns[0].id });
    (world.call(world.person(), "agents.rewind", rewind).await).unwrap();
    let back = decisions().await;
    assert_eq!(back.as_array().unwrap().len(), 1, "{back}");
    assert_eq!(back[0]["task"], forked["thread"], "{back}");
    let archive = json!({ "thread": task });
    (world.call(world.person(), "agents.archive", archive).await).unwrap();
    world.delete(world.person(), &task).await.unwrap();
    let left = decisions().await;
    assert_eq!(left.as_array().unwrap().len(), 1, "{left}");
    assert_eq!(
        (&left[0]["task"], &left[0]["answer"]),
        (&forked["thread"], &json!("Three columns"))
    );
}

/// A decision is on a pull request's or an issue's page, in its one form
/// (#3445): another Task reads those on it, whatever the case it writes,
/// and one that asks on it again is asked all the same and told the
/// answer given before. Anything else is refused, a bare `#12` too.
#[tokio::test]
async fn a_decision_is_read_by_what_it_is_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember apples").await;
    let choices = json!([{ "name": "Merge" }, { "name": "Wait" }]);
    let on = "https://github.com/Owner/Name/pull/12#issuecomment-1";
    let first =
        json!({ "title": "Merge it?", "about": "It is green.", "choices": choices, "on": on });
    let told = (world.call(agent_of(&view), "agents.ask", first).await).unwrap();
    assert!(!told.as_str().unwrap().contains("before"), "{told}");
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();

    let (other, view) = world.finish(None, "hi there").await;
    let agent = agent_of(&view);
    let decisions_on = |on: &str| {
        let read = world.call(agent, "agents.decisions", json!({ "on": on }));
        async { read.await.map(|read| read["decisions"].clone()) }
    };
    let found = decisions_on("https://github.com/owner/name/pull/12")
        .await
        .unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found[0]["on"], "https://github.com/Owner/Name/pull/12");
    assert_eq!(found[0]["about"], "It is green.");
    let none = decisions_on("https://github.com/owner/name/issues/13")
        .await
        .unwrap();
    assert_eq!(none, json!([]));
    for bad in ["#12", "the merge"] {
        let refused = decisions_on(bad).await.unwrap_err();
        assert!(
            refused.message.contains("pull request's or issue's page"),
            "{refused:?}"
        );
        let ask = json!({ "title": "Merge?", "about": "Green.", "choices": choices, "on": bad });
        assert!(
            (world.call(agent, "agents.ask", ask).await).is_err(),
            "{bad}"
        );
    }

    // Asked again before either is answered, it is asked all the same;
    // answered the later first, what the Person answered last stands.
    let again = json!({ "title": "Merge now?", "about": "Still green.", "choices": choices,
        "on": "https://github.com/owner/name/issues/12" });
    (world.call(agent, "agents.ask", again).await).unwrap();
    let view = world.until(&other, |v| own_asked(v).is_some()).await;
    let (later, ..) = own_asked(&view).unwrap();
    let both = decisions_on(on).await.unwrap();
    assert_eq!(
        both.as_array().unwrap().len(),
        2,
        "asked all the same: {both}"
    );
    assert_eq!(both[0]["title"], "Merge now?", "the latest first");
    for (item, answer) in [(later, "1"), (item, "2")] {
        // As a window from before asks, strictly, to post it too: the
        // answer counts, and goes on no page (#4297).
        let answer = json!({ "item": item, "choice": "accept", "values": { "answer": answer },
            "post": true });
        let window = Caller::from(world.person()).strictly(true);
        let command = Some(CommandId::new());
        let answered = (world.kernel).call(
            window,
            "agents.answer",
            Some(world.project),
            command,
            answer,
        );
        answered.await.unwrap();
        // The next is answered once the clock passed this one's answer, so
        // the two are told apart by when (a millisecond each).
        let given = banda_kernel::now_ms();
        while banda_kernel::now_ms() <= given {
            tokio::task::yield_now().await;
        }
    }
    let read = world.call(
        agent,
        "agents.decisions",
        json!({ "on": on, "answered": true }),
    );
    let last = read.await.unwrap()["decisions"].clone();
    assert_eq!(last[0]["title"], "Merge it?", "by when answered");
    assert_eq!(last[1]["title"], "Merge now?");
    let third =
        json!({ "title": "Merge at last?", "about": "Green.", "choices": choices, "on": on });
    let told = (world.call(agent, "agents.ask", third).await).unwrap();
    let told = told.as_str().unwrap();
    assert!(
        told.starts_with("Asked before in the Task")
            && told.contains("Your Person answered \"Merge it?\": Wait. The latest answer stands."),
        "{told}"
    );
}

/// More decisions than a page holds are read on from where it ended, as
/// `earlier` names it; the last page names none, and a page that begins at
/// what is no entry is refused.
#[tokio::test]
async fn older_decisions_are_read_a_page_at_a_time() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "remember apples").await;
    let agent = agent_of(&view);
    for at in 0..53 {
        let ask = json!({ "title": format!("Q{at}"), "about": "Both are built.",
            "choices": [{ "name": "Merge" }, { "name": "Wait" }] });
        (world.call(agent, "agents.ask", ask).await).unwrap();
    }
    let page = |ask: Value| world.call(agent, "agents.decisions", ask);
    let count = |page: &Value| page["decisions"].as_array().unwrap().len();
    let first = page(json!({})).await.unwrap();
    assert_eq!(count(&first), 50);
    assert_eq!(first["earlier"], first["decisions"][49]["item"]);
    let last = page(json!({ "before": first["earlier"] })).await.unwrap();
    assert_eq!(count(&last), 3);
    assert!(last.get("earlier").is_none(), "{last}");

    let gone = json!({ "before": banda_agents::model::ItemId::new() });
    let refused = page(gone).await.unwrap_err();
    assert!(refused.message.contains("with no `before`"), "{refused:?}");
}
