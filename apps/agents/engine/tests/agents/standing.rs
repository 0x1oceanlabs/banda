use super::*;

/// After each change the engine says where the Task stands (ADR 0169,
/// decision 2): what it said last comes to what a list read now says, and
/// a change of two facts, as an archive that wakes, says it once.
#[tokio::test]
async fn where_a_task_stands_is_said_after_each_change() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;
    let stands = |stand: &str| json!({ "stand": stand });
    let done = json!({ "stand": "turn", "calls": "done" });
    let mut walked = Vec::new();
    for step in ["done", "seen", "later", "archived"] {
        match step {
            "seen" => {
                let read = json!({ "thread": thread });
                world.call(person, "agents.read", read).await.unwrap();
            }
            "later" => {
                let later = world.later(person, &thread, Some(in_an_hour()));
                later.await.unwrap();
            }
            "archived" => {
                world.archive(person, &thread, true).await.unwrap();
            }
            _ => {}
        }
        walked.push(whatever_since(&stands_said(&world, &thread).await));
    }
    let walk = [done, stands("open"), stands("later"), stands("archived")];
    assert_eq!(walked, walk);
    // Another Task's word comes once all of this one's facts are heard.
    let (control, _) = world.finish(None, "and another").await;
    stands_said(&world, &control).await;
    // At work, its turn, open, Later, archived: once each, and the wake
    // the archive made is not said apart.
    let mut said = world.facts("thread.stands").await;
    said.retain(|fact| fact.subject.as_deref() == thread.as_str());
    assert_eq!(said.len(), 5, "{said:?}");
}

/// #3425, slice 1b: where a Task stands names whose marks it was worked
/// out with, the Person the Task acts for.
#[tokio::test]
async fn where_a_task_stands_names_whose_marks_it_was_read_with() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    stands_said(&world, &thread).await;
    let said = world.facts("thread.stands").await;
    assert!(!said.is_empty());
    for fact in said {
        assert_eq!(fact.payload["person"], json!(world.owner), "{fact:?}");
    }
}

/// The row the engine said last of `thread` by `thread.listed`, once it
/// is the Task's part of what a list read says now: it says it after the
/// change that moved the row, so a test waits for it.
async fn row_said(world: &World, thread: &Value) -> Value {
    let listed = json!(world.listed(thread).await.shared());
    let said = async || {
        let said = world.facts("thread.listed").await;
        let last = said
            .iter()
            .rfind(|fact| fact.subject.as_deref() == thread.as_str());
        last.map(|fact| fact.payload["row"].clone())
    };
    for _ in 0..500 {
        if said().await.as_ref() == Some(&listed) {
            return listed;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!(
        "the engine did not say the row {listed}, but {:?}",
        said().await
    );
}

/// P4-5: after each change the engine says a Task's row whole, as a list
/// reads it, but for what is its reader's own, which no fact carries: a
/// fact is heard by every follower of the Project, so another Person
/// hears no part of its Person's marks. A mark of theirs says no row, and
/// a list says it follows rows.
#[tokio::test]
async fn a_task_s_row_is_said_whole_with_no_reader_s_own_part() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;
    assert!(world.threads().await.rows);
    row_said(&world, &thread).await;

    // Their own marks: read, pinned and put off. Where it stands moves,
    // and the row does not.
    let rows = world.facts("thread.listed").await.len();
    let one = json!({ "thread": thread });
    let mine = json!({ "thread": thread, "mine": true });
    for (method, params) in [
        ("agents.read", &one),
        ("agents.unread", &one),
        ("agents.archive", &mine),
        ("agents.unarchive", &mine),
        ("agents.read", &one),
    ] {
        world.call(person, method, params.clone()).await.unwrap();
    }
    let pin = json!({ "thread": thread, "pinned": true });
    world.call(person, "agents.pin", pin).await.unwrap();
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    let listed = world.listed(&thread).await;
    assert!(listed.seen.is_some() && listed.pinned.is_some() && listed.later.is_some());
    stands_said(&world, &thread).await;
    assert_eq!(world.facts("thread.listed").await.len(), rows);

    // What is the Task's says it again: its title, and a turn. Only the
    // turn moved the Task itself, and that names whom `thread.stands` was
    // said for, by which another's list reads its row again (#3425).
    let moved_for = async |from: usize| {
        let said = world.facts("thread.listed").await.split_off(from);
        let mut said: Vec<Value> = (said.iter())
            .map(|fact| fact.payload["moved_for"].clone())
            .collect();
        said.dedup();
        said
    };
    assert!(moved_for(0).await.contains(&json!(world.owner)));
    world.rename(&thread, Some("herons")).await.unwrap();
    assert_eq!(row_said(&world, &thread).await["title"], "herons");
    assert_eq!(moved_for(rows).await, [Value::Null], "a title");
    let rows = world.facts("thread.listed").await.len();
    world.finish(Some(&thread), "and again").await;
    row_said(&world, &thread).await;
    assert!(
        moved_for(rows).await.contains(&json!(world.owner)),
        "a turn"
    );

    let own = [
        "later", "seen", "rung", "unread", "hears", "of", "hidden", "pinned", "stands", "can",
        "manages", "doing",
    ];
    for fact in world.facts("thread.listed").await {
        let row = fact.payload["row"].as_object().unwrap();
        let theirs: Vec<_> = own.iter().filter(|key| row.contains_key(**key)).collect();
        assert!(theirs.is_empty(), "{theirs:?} in {row:?}");
    }
    // Another Person who reads the list, where they may, reads none of
    // theirs either.
    let stranger = Participant::Person(PersonId::new());
    let theirs = world.call(stranger, "agents.tasks", json!({ "task": thread }));
    if let Ok(theirs) = theirs.await {
        let row = &theirs["tasks"][0];
        for key in ["seen", "pinned", "later"] {
            assert!(row.get(key).is_none(), "{key} in {row}");
        }
    }
}

/// #3425: a change of whom Tasks call may move where any Task stands for
/// whoever reads it, and moves no Task itself: it is said once, with no
/// Task named, so each list is read again.
#[tokio::test]
async fn a_change_of_whom_tasks_call_has_each_list_read_again() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let world = World::new_with(root.path(), agents).await;
    let (thread, _) = world.finish(None, "hello").await;
    stands_said(&world, &thread).await;
    assert!(world.facts("marks.moved").await.is_empty());
    let file = config.path().join("agents.toml");
    std::fs::write(&file, "rings = \"never\"\n").unwrap();
    for _ in 0..500 {
        if !world.facts("marks.moved").await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(world.facts("marks.moved").await.len(), 1);
    // Unread for them, with no call.
    let stands = stands_said(&world, &thread).await;
    assert_eq!(stands["quiet"], true, "{stands}");
}

/// A mark of its Person's is answered with where the Task stands, even
/// where it stood (ADR 0169, decision 4): the window drew the row ahead
/// of that word, and only the word puts it right.
#[tokio::test]
async fn a_mark_of_the_persons_is_answered_where_the_task_stood() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;
    let later = json!({ "stand": "later" });
    // Its turn's end said first, so the next word is the Later's.
    stands_said(&world, &thread).await;
    let put_off = || async {
        let said = world.facts("thread.stands").await.len();
        let off = world.later(person, &thread, Some(in_an_hour()));
        off.await.unwrap();
        for _ in 0..500 {
            if world.facts("thread.stands").await.len() > said {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the engine said nothing after the Later");
    };
    put_off().await;
    assert_eq!(said_to_stand(&world, &thread).await, later);
    // Put off again, it stands where it stood, and is said again.
    put_off().await;
    assert_eq!(said_to_stand(&world, &thread).await, later);
}

/// `agents.toml` says whether a Plan that waits holds its Task in Your
/// turn, and the engine hears the file change (ADR 0169, decision 2): it
/// says where the Task stands again, with no fact about the Task.
#[tokio::test]
async fn a_change_of_agents_toml_moves_a_task_its_plan_holds() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let world = World::new_with(root.path(), agents).await;
    let (thread, _) = world.finish(None, "hello").await;
    let read = json!({ "thread": thread });
    world
        .call(world.person(), "agents.read", read)
        .await
        .unwrap();
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let steps = json!([{ "text": "Amend it", "state": "waits", "needs": "Read #1" }]);
    let plan = json!({ "steps": steps });
    world.call(agent, "agents.plan", plan).await.unwrap();
    let held = json!({ "stand": "turn", "calls": "held" });
    let stands = async || whatever_since(&stands_said(&world, &thread).await);
    assert_eq!(stands().await, held);

    let file = config.path().join("agents.toml");
    for (says, then) in [("false", json!({ "stand": "open" })), ("true", held)] {
        std::fs::write(&file, format!("waits-in-inbox = {says}\n")).unwrap();
        assert_eq!(stands().await, then, "{says}");
    }
}
