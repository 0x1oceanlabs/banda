use super::*;

/// An Agent of a trusted Project archives another Task as its Person does
/// (ADR 0162), and a Later of it ends with that: but none that a Person
/// put off Someday, which only a Person ends (#3582).
#[tokio::test]
async fn an_agent_archives_another_task_but_none_its_person_put_off_someday() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "hello").await;
    let person = world.person();
    let agent = agent_of(&view);
    let archives =
        |thread: &Value| world.by_pass(agent, "agents.archive", json!({ "thread": thread }));
    let (done, _) = world.finish(None, "hi there").await;
    archives(&done).await.unwrap();
    assert!(world.listed(&done).await.archived.is_some());

    let (sleeps, _) = world.finish(None, "hi there").await;
    let hour = Some(in_an_hour());
    world.later(person, &sleeps, hour).await.unwrap();
    archives(&sleeps).await.unwrap();
    assert!(world.listed(&sleeps).await.archived.is_some());
    assert!(world.later_of(&sleeps).await.unwrap().woke.is_some());

    let (kept, _) = world.finish(None, "hi there").await;
    let someday = json!({ "thread": kept, "someday": true });
    world.call(person, "agents.later", someday).await.unwrap();
    let refused = archives(&kept).await.unwrap_err();
    assert!(refused.message.contains("Someday"), "{refused:?}");
    // Nor one another Person of the Project put off so.
    let (sql, _) = store_in(root.path(), world.project);
    let theirs = sql.execute(
        "UPDATE agents_views SET person = ?1 WHERE thread = ?2",
        rusqlite::params![PersonId::new(), kept.as_str().unwrap()],
    );
    assert_eq!(theirs.unwrap(), 1);
    assert!(world.later_of(&kept).await.is_none(), "not this Person's");
    let refused = archives(&kept).await.unwrap_err();
    assert!(refused.message.contains("Someday"), "{refused:?}");
    assert!(world.listed(&kept).await.archived.is_none());
    world.archive(person, &kept, true).await.unwrap();

    // Nor one that goes on by itself as its time comes.
    let (sent, _) = failing(&world, "flaky please").await;
    let goes_on = &sent["task"];
    let later = json!({ "thread": goes_on, "resume": true, "until": in_an_hour() });
    world.call(person, "agents.later", later).await.unwrap();
    let refused = archives(goes_on).await.unwrap_err();
    assert!(refused.message.contains("by itself"), "{refused:?}");
    assert!(world.later_of(goes_on).await.unwrap().woke.is_none());
}

/// Waits into the next millisecond, so what happens next is later than
/// what happened before by the engine's clock.
async fn a_moment() {
    tokio::time::sleep(Duration::from_millis(2)).await;
}

#[tokio::test]
async fn a_person_archives_a_thread_and_brings_it_back_and_nothing_moves_in_the_list() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let (later, _) = world.finish(None, "hi there").await;
    let person = world.person();
    let changed = world.changed(&thread).await;
    let order = |list: ThreadList| list.threads.iter().map(|t| t.thread.id).collect::<Vec<_>>();
    let before = order(world.threads().await);

    world.archive(person, &thread, true).await.unwrap();
    let listed = world.listed(&thread).await;
    let at = listed.archived.expect("the list says it is archived").at;
    assert!(at >= changed);
    assert!(listed.is_archived());
    assert_eq!(listed.thread.updated_at, changed, "a mark moves nothing");
    assert_eq!(order(world.threads().await), before);
    let archived = world.facts("thread.archived").await;
    assert_eq!(archived.len(), 1);
    // Its `at` is the event's own, the host's time.
    assert_eq!(archived[0].payload, json!({ "thread": thread }));
    assert_eq!((archived[0].at, archived[0].author), (at, person));
    assert!(!world.listed(&later).await.is_archived());
    // An Agent reads it in its `threads`, as the window does.
    let agent = agent_of(&view);
    let seen = world.call(agent, "agents.tasks", json!({})).await.unwrap();
    let theirs = seen["tasks"].as_array().unwrap();
    let theirs = theirs.iter().find(|t| t["id"] == thread).unwrap();
    assert_eq!(theirs["archived"], json!({ "at": at }));

    // Archived already, with nothing new since, it writes nothing.
    world.archive(person, &thread, true).await.unwrap();
    assert_eq!(world.listed(&thread).await.archived.unwrap().at, at);
    assert_eq!(world.facts("thread.archived").await.len(), 1);

    // An Agent's pass keeps it in its Project: there, if its Person
    // trusts it, it archives a Thread and brings it back as its Person
    // does (ADR 0162); in one they do not trust, it does neither.
    let as_agent = |archived: bool| {
        let method = if archived {
            "agents.archive"
        } else {
            "agents.unarchive"
        };
        world.by_pass(agent, method, json!({ "thread": thread }))
    };
    let trust = |trusted: bool| json!({ "project": world.project, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    for archived in [true, false] {
        let refused = as_agent(archived).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    }
    assert!(world.listed(&thread).await.is_archived());
    let trusted = world.call_in(None, person, "projects.trust", trust(true));
    trusted.await.unwrap();
    as_agent(false).await.unwrap();
    assert!(!world.listed(&thread).await.is_archived());
    as_agent(true).await.unwrap();
    assert!(world.listed(&thread).await.is_archived());
    let theirs = world.facts("thread.archived").await;
    assert_eq!((theirs.len(), theirs[1].author), (2, agent));
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.archive(person, &nowhere, true).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    world.archive(person, &thread, false).await.unwrap();
    let listed = world.listed(&thread).await;
    assert_eq!((listed.archived, listed.is_archived()), (None, false));
    assert_eq!(listed.thread.updated_at, changed);
    let back = world.facts("thread.unarchived").await;
    assert_eq!(back.len(), 2, "the Agent's and the Person's");
    assert_eq!(back[1].payload, json!({ "thread": thread }));
    // Back already, it stays so, and nothing is written.
    world.archive(person, &thread, false).await.unwrap();
    assert_eq!(world.facts("thread.unarchived").await.len(), 2);
    assert_eq!(order(world.threads().await), before);
}

#[tokio::test]
async fn a_person_pins_a_task_archive_takes_the_pin_off_and_a_later_keeps_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let person = world.person();
    let changed = world.changed(&thread).await;
    let pin = |who: Participant, pinned: bool| {
        world.call(
            who,
            "agents.pin",
            json!({ "thread": thread, "pinned": pinned }),
        )
    };

    pin(person, true).await.unwrap();
    let at = world
        .listed(&thread)
        .await
        .pinned
        .expect("the list says it");
    assert_eq!(
        world.changed(&thread).await,
        changed,
        "a mark moves nothing"
    );
    let pins = world.facts("thread.pinned").await;
    assert_eq!(pins.len(), 1);
    let pinned = json!({ "thread": thread, "pinned": true, "person": world.owner });
    assert_eq!(pins[0].payload, pinned);
    assert_eq!((pins[0].at, pins[0].author), (at, person));
    // Its card says it too, as the cards of every Project and machine do.
    let short = world.call(person, "agents.tasks", json!({ "short": true }));
    let short = short.await.unwrap();
    let card = short["cards"].as_array().unwrap();
    let card = card.iter().find(|c| c["task"] == thread).unwrap();
    assert_eq!(card["pinned"], json!(at));

    // Pinned again, it keeps its moment, and nothing is written.
    a_moment().await;
    pin(person, true).await.unwrap();
    assert_eq!(world.listed(&thread).await.pinned, Some(at));
    assert_eq!(world.facts("thread.pinned").await.len(), 1);

    // A Later keeps it.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.listed(&thread).await.pinned, Some(at));

    // An Agent of a Project its Person trusts pins as they do (ADR 0162);
    // of one they do not, it is refused.
    let agent = agent_of(&view);
    let as_agent = |pinned: bool| {
        let params = json!({ "thread": thread, "pinned": pinned });
        world.by_pass(agent, "agents.pin", params)
    };
    let trust = |trusted: bool| json!({ "project": world.project, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    let refused = as_agent(false).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.listed(&thread).await.pinned, Some(at));
    let trusted = world.call_in(None, person, "projects.trust", trust(true));
    trusted.await.unwrap();
    as_agent(false).await.unwrap();
    assert_eq!(world.listed(&thread).await.pinned, None);
    as_agent(true).await.unwrap();
    let theirs = world.facts("thread.pinned").await;
    assert_eq!((theirs.len(), theirs[2].author), (3, agent));
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let params = json!({ "thread": nowhere, "pinned": true });
    let refused = world.call(person, "agents.pin", params).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    // Archive takes it off: what is put away is not kept at hand.
    world.archive(person, &thread, true).await.unwrap();
    assert_eq!(world.listed(&thread).await.pinned, None);
    let pins = world.facts("thread.pinned").await;
    assert_eq!(pins.len(), 3, "the archive's own fact says it");
    // In Archive, it is refused a pin; brought back, it takes one.
    let refused = pin(person, true).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(world.listed(&thread).await.pinned, None);
    world.archive(person, &thread, false).await.unwrap();
    pin(person, true).await.unwrap();
    assert!(world.listed(&thread).await.pinned.is_some());
}

/// No count cuts a pinned Task: a `limit` lists the latest so many and
/// every pinned one besides, as its short cards do (#3279).
#[tokio::test]
async fn a_limit_keeps_every_pinned_task_besides_the_latest() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (old, _) = world.finish(None, "hello").await;
    let (latest, _) = world.finish(None, "hello").await;
    let person = world.person();
    let pin = |pinned: bool| {
        let params = json!({ "thread": old, "pinned": pinned });
        world.call(person, "agents.pin", params)
    };
    let (one, both) = (vec![latest.clone()], vec![latest, old.clone()]);
    let long = || async {
        let params = json!({ "limit": 1 });
        let listed = world.call(person, "agents.tasks", params).await.unwrap();
        let tasks = listed["tasks"].as_array().unwrap();
        tasks
            .iter()
            .map(|task| task["id"].clone())
            .collect::<Vec<_>>()
    };
    let short = || async {
        let params = json!({ "limit": 1, "short": true });
        let listed = world.call(person, "agents.tasks", params).await.unwrap();
        let cards = listed["cards"].as_array().unwrap();
        cards
            .iter()
            .map(|card| card["task"].clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(long().await, one);
    pin(true).await.unwrap();
    assert_eq!(long().await, both);
    assert_eq!(short().await, both);
    // Its pin off, it is cut again.
    pin(false).await.unwrap();
    assert_eq!(long().await, one);
    assert_eq!(short().await, one);
}

#[tokio::test]
async fn a_thread_at_work_or_that_asks_cannot_be_archived_nor_deleted() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let asks = world.send(None, "please ask first").await;
    world.until(&asks["task"], asking).await;
    let works = world.send(None, "wait for me").await;
    let thread = &works["task"];
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;

    // Each is refused, in words that say why.
    for (each, why) in [(&asks["task"], "answer it"), (thread, "at work")] {
        let archived = world.archive(person, each, true).await.unwrap_err();
        let deleted = world.delete(person, each).await.unwrap_err();
        for refused in [archived, deleted] {
            assert_eq!(refused.code, Code::Conflict, "{refused:?}");
            assert!(refused.message.contains(why), "{}", refused.message);
        }
    }
    assert!(world.listed(thread).await.archived.is_none());
    assert!(world.facts("thread.archived").await.is_empty());
    assert!(world.facts("thread.deleted").await.is_empty());
}

/// A Task's `can` in the list says what its Person may do with it, as its
/// commands decide it (P1-11): each command is tried after the list is
/// read, so one rule asked two ways is held equal; and the last
/// `thread.stands` said of it says the same, so the list follows it with
/// no read. An Agent reads none.
#[tokio::test]
async fn a_task_s_can_in_the_list_says_what_its_commands_do() {
    use banda_agents::model::TaskCan;
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    // `thread`'s `can` as listed, and each command tried on it after: a
    // pin and an archive are taken back, so the next is tried on the same
    // state, and the delete goes last.
    let held = async |thread: &Value| {
        let can = world.listed(thread).await.can;
        let can = can.expect("a Person reads what they may do");
        // What the engine said last of it comes to the list: where it
        // stands, and its `can`, which a main Arc changes alone, said a
        // moment after the change (#4287).
        stands_said(&world, thread).await;
        let said_can = async || {
            let said = world.facts("thread.stands").await;
            let last = said.iter().rfind(|fact| fact.payload["thread"] == *thread);
            last.map(|fact| fact.payload["can"].clone())
        };
        for _ in 0..500 {
            if said_can().await == Some(json!(can)) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(said_can().await, Some(json!(can)), "{thread}");
        let pin = async |pinned: bool| {
            let params = json!({ "thread": thread, "pinned": pinned });
            world.call(person, "agents.pin", params).await
        };
        let pinned = pin(true).await.is_ok();
        if pinned {
            pin(false).await.unwrap();
        }
        let was = world.listed(thread).await.is_archived();
        let archived = world.archive(person, thread, true).await.is_ok();
        if archived && !was {
            world.archive(person, thread, false).await.unwrap();
        }
        let deleted = world.delete(person, thread).await.is_ok();
        let done = TaskCan {
            archive: archived,
            delete: deleted,
            pin: pinned,
            ..TaskCan::default()
        };
        assert_eq!(can, done, "{thread}");
        can
    };
    let all = |archive, delete, pin| TaskCan {
        archive,
        delete,
        pin,
        ..TaskCan::default()
    };

    // At rest, it is archived and pinned; not deleted outside Archive.
    let (idle, view) = world.finish(None, "hello").await;
    assert_eq!(held(&idle).await, all(true, false, true));
    // In Archive, it is deleted; never pinned.
    let (away, _) = world.finish(None, "put it away").await;
    world.archive(person, &away, true).await.unwrap();
    assert_eq!(held(&away).await, all(true, true, false));
    // Their main Arc is neither archived nor deleted.
    let (main, _) = world.finish(None, "keep it all in view").await;
    arc_by(&world, person, world.project, &main, true)
        .await
        .unwrap();
    world.until(&main, |v| v.thread.main).await;
    assert_eq!(held(&main).await, all(false, false, true));
    // One that asks, and one at work, are put away by neither.
    let asks = world.send(None, "please ask first").await;
    world.until(&asks["task"], asking).await;
    assert_eq!(held(&asks["task"]).await, all(false, false, true));
    let works = world.send(None, "wait for me").await;
    let running = |v: &ThreadView| state(v, &works["turn"]) == Some(TurnState::Running);
    world.until(&works["task"], running).await;
    assert_eq!(held(&works["task"]).await, all(false, false, true));

    // An Agent reads no `can`: what it may do its pass says.
    let read = world.call(agent_of(&view), "agents.tasks", json!({})).await;
    let list: ThreadList = serde_json::from_value(read.unwrap()).unwrap();
    assert!(list.threads.iter().all(|listed| listed.can.is_none()));
}

#[tokio::test]
async fn a_person_deletes_a_thread_and_it_leaves_every_list_and_the_project() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let (other, theirs) = world.finish(None, "hi there").await;
    let person = world.person();
    world.archive(person, &thread, true).await.unwrap();

    // Only a Person deletes a Thread: not its own Agent, nor another's.
    for agent in [agent_of(&view), agent_of(&theirs)] {
        let refused = world.delete(agent, &thread).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    }
    assert!(world.listed(&thread).await.is_archived());
    assert!(world.facts("thread.deleted").await.is_empty());

    world.delete(person, &thread).await.unwrap();
    let listed = |list: ThreadList| list.threads.iter().map(|t| json!(t.thread.id)).collect();
    let ids: Vec<Value> = listed(world.threads().await);
    assert_eq!(ids, std::slice::from_ref(&other));
    // An Agent reads it gone in its `threads` too, and no one reads it.
    let seen = world
        .call(agent_of(&theirs), "agents.tasks", json!({}))
        .await
        .unwrap();
    let ids: Vec<Value> = listed(serde_json::from_value(seen).unwrap());
    assert_eq!(ids, std::slice::from_ref(&other));
    let gone = world
        .call(person, "agents.task", json!({ "thread": thread }))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound);

    // One fact says so, of the Thread, by its Person; the log keeps what
    // it said before, as after a rewind.
    let deleted = world.facts("thread.deleted").await;
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].payload, json!({ "thread": thread }));
    assert_eq!(deleted[0].subject.as_deref(), thread.as_str());
    assert_eq!(deleted[0].author, person);
    let posted = world.facts("message.posted").await;
    assert!(
        posted
            .iter()
            .any(|e| e.subject.as_deref() == thread.as_str())
    );

    // Gone already, or never there, it is not found.
    let again = world.delete(person, &thread).await.unwrap_err();
    assert_eq!(again.code, Code::NotFound);
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.delete(person, &nowhere).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert_eq!(world.facts("thread.deleted").await.len(), 1);

    // The other Thread goes on as before. Archived, and written to after,
    // it left Archive, so a Delete chosen there is refused and keeps what
    // came.
    world.archive(person, &other, true).await.unwrap();
    a_moment().await;
    let (_, view) = world.finish(Some(&other), "still here?").await;
    assert_eq!(view.turns.len(), 2);
    let refused = world.delete(person, &other).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("not in Archive"),
        "{}",
        refused.message
    );
    assert_eq!(world.facts("thread.deleted").await.len(), 1);
    assert_eq!(world.thread(&other).await.turns.len(), 2);
}

#[tokio::test]
async fn a_deleted_thread_takes_back_what_waits_in_it_and_the_thread_that_asked_hears_so() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (a, asking) = world.finish(None, "hello").await;
    let works = world.send(None, "wait for me").await;
    let thread = &works["task"];
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;
    let waiting = world.send(Some(thread), "and then this").await;

    // Stopped, its queue is held, and A's Agent writes into it too.
    world.on_turn("agents.stop", &works["turn"]).await.unwrap();
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    let asked = world
        .write(agent_of(&asking), Some(thread), "count the files")
        .await
        .unwrap();
    // It is told so: its turn waits for that Task's Person.
    let paused = asked["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("until its Person"), "{asked}");
    assert_eq!(waiting["paused"], Value::Null, "nothing held it then");
    world.archive(person, thread, true).await.unwrap();

    // Deleted from Archive, it goes with what waited in it.
    world.delete(person, thread).await.unwrap();
    let left = world.threads().await.threads;
    assert!(left.iter().all(|t| json!(t.thread.id) != *thread));
    for turn in [&waiting["turn"], &asked["turn"]] {
        let gone = world.on_turn("agents.withdraw", turn).await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
    }
    assert!(world.facts("thread.unarchived").await.is_empty());
    // A hears back, as from a withdraw, and goes on (ADR 0019).
    let view = world.until(&a, settled(2)).await;
    let said = texts(&view);
    let answer = "message: Its turn ended withdrawn.".to_owned();
    assert!(said.contains(&answer), "{said:?}");
}

#[tokio::test]
async fn archiving_wakes_a_put_off_thread_and_a_later_takes_it_out_of_archive() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let person = world.person();
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world.archive(person, &thread, true).await.unwrap();
    assert_eq!(world.woke(&thread).await, Some(Wake::Woken));
    assert!(world.listed(&thread).await.is_archived());
    // It woke, then was archived, in the one command.
    let woke = world.facts("thread.woke").await;
    let archived = world.facts("thread.archived").await;
    assert_eq!(woke[0].seq + 1, archived[0].seq);

    // Put off again, it leaves Archive, whoever puts it off.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    let listed = world.listed(&thread).await;
    assert_eq!(listed.archived, None);
    assert_eq!(world.woke(&thread).await, None, "it sleeps");
    let back = world.facts("thread.unarchived").await;
    assert_eq!((back.len(), back[0].author), (1, person));
    world.archive(person, &thread, true).await.unwrap();
    let agent = agent_of(&view);
    world
        .later(agent, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.listed(&thread).await.archived, None);
    let back = world.facts("thread.unarchived").await;
    assert_eq!((back.len(), back[1].author), (2, agent));
    // A Later of a Thread not archived writes no such fact.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.facts("thread.unarchived").await.len(), 2);
}

#[tokio::test]
async fn anything_new_after_the_archive_brings_the_thread_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let person = world.person();
    world.archive(person, &thread, true).await.unwrap();
    let at = world.listed(&thread).await.archived.unwrap().at;

    // A new turn takes the mark off.
    a_moment().await;
    let (_, view) = world.finish(Some(&thread), "remember pears").await;
    let listed = world.listed(&thread).await;
    assert_eq!(listed.archived, None);
    assert!(listed.thread.updated_at > at);
    assert!(!listed.is_archived());
    let back = world.facts("thread.unarchived").await;
    assert_eq!((back.len(), back[0].author), (1, person));
    // What may be done with the turn it brings is said after the message
    // that brings it, which names that turn (#5150).
    let posted = world.facts("message.posted").await;
    let can = world.facts("thread.can").await;
    let said = can.iter().find(|can| can.seq > back[0].seq).unwrap();
    let last = posted.last().unwrap().seq;
    assert!(said.seq > last, "thread.can at {} before {last}", said.seq);

    // Archived again, it is archived from now.
    world.archive(person, &thread, true).await.unwrap();
    let listed = world.listed(&thread).await;
    assert!(listed.archived.unwrap().at > at && listed.is_archived());
    assert_eq!(world.facts("thread.archived").await.len(), 2);

    // Taken back to before a message, it changes nothing a list orders
    // by, so it stays archived; the message sent again brings it back.
    let pears = view.turns[1].id;
    world
        .call(person, "agents.rewind", json!({ "turn": pears }))
        .await
        .unwrap();
    assert!(world.listed(&thread).await.is_archived());
    a_moment().await;
    let sent = world.send(Some(&thread), "remember plums").await;
    assert!(!world.listed(&thread).await.is_archived());
    world.ended(&sent).await;
    assert!(!world.listed(&thread).await.is_archived());

    // Back, its time opens a turn, as one in Archive has none (#3197).
    let turns = world.thread(&thread).await.turns.len();
    let wait = json!({ "after": "0.01m" });
    world
        .call(agent_of(&view), "agents.wait", wait)
        .await
        .unwrap();
    world.until(&thread, |v| v.turns.len() == turns + 1).await;
}

#[tokio::test]
async fn a_window_moves_the_archives_it_kept_to_the_host_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (kept, view) = world.finish(None, "hello").await;
    let (marked, _) = world.finish(None, "hello again").await;
    let (sleeps, _) = world.finish(None, "good night").await;
    world.archive(person, &marked, true).await.unwrap();
    let marked_at = world.listed(&marked).await.archived.unwrap().at;
    world
        .later(person, &sleeps, Some(in_an_hour()))
        .await
        .unwrap();
    let changed = world.every_changed().await;
    let nowhere = json!(banda_agents::model::ThreadId::new());
    // By ID only: the host stamps the moment (ADR 0096, decision 7).
    let marks = json!({ "archived": [
        // Moved, archived from now.
        kept,
        // The host's own mark stays.
        marked,
        // A Thread it does not know.
        nowhere,
        // One that sleeps.
        sleeps,
        // The same one twice.
        kept,
    ] });

    // Only a Person moves them.
    let agent = agent_of(&view);
    let call = |who| world.call(who, "agents.import_marks", marks.clone());
    assert_eq!(call(agent).await.unwrap_err().code, Code::Forbidden);
    assert_eq!(world.listed(&kept).await.archived, None);

    a_moment().await;
    let before = banda_kernel::now_ms();
    assert_eq!(call(person).await.unwrap(), json!({ "count": 1 }));
    let after = banda_kernel::now_ms();
    let listed = world.listed(&kept).await;
    let at = listed.archived.unwrap().at;
    assert!((before..=after).contains(&at), "{at}");
    assert!(listed.is_archived());
    assert_eq!(world.listed(&marked).await.archived.unwrap().at, marked_at);
    assert_eq!(world.listed(&sleeps).await.archived, None);
    assert_eq!(world.every_changed().await, changed, "nothing moved");

    // One fact, of no one Thread, says marks moved; the list reads again.
    let moved = world.facts("marks.moved").await;
    assert_eq!(moved.len(), 1);
    assert_eq!(
        (&moved[0].payload, &moved[0].subject, moved[0].at),
        (&json!({}), &None, at)
    );
    assert_eq!(
        world.facts("thread.archived").await.len(),
        1,
        "the one by hand"
    );

    // Moved again, nothing moves, and nothing is said.
    assert_eq!(call(person).await.unwrap(), json!({ "count": 0 }));
    let nothing = world.call(person, "agents.import_marks", json!({})).await;
    assert_eq!(nothing.unwrap(), json!({ "count": 0 }));
    assert_eq!(world.facts("marks.moved").await.len(), 1);
}

#[tokio::test]
async fn an_import_leaves_a_thread_at_work_or_that_asks() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let asks = world.send(None, "please ask first").await;
    world.until(&asks["task"], asking).await;
    let works = world.send(None, "wait for me").await;
    world
        .until(&works["task"], |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;

    let marks = json!({ "archived": [asks["task"], works["task"]] });
    let moved = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(moved.unwrap(), json!({ "count": 0 }));
    assert_eq!(world.listed(&asks["task"]).await.archived, None);
    assert_eq!(world.listed(&works["task"]).await.archived, None);
    assert!(world.facts("marks.moved").await.is_empty());
}

#[tokio::test]
async fn an_import_too_big_or_with_marks_this_host_does_not_know_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;

    // At most 10,000 marks at once, as many as a window kept.
    let mut many = vec![thread.clone()];
    many.extend((0..10_000).map(|_| json!(banda_agents::model::ThreadId::new())));
    let marks = json!({ "archived": many });
    let refused = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);
    many.pop();
    let marks = json!({ "archived": many });
    let moved = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(moved.unwrap(), json!({ "count": 1 }));

    // As many seen marks again, which a window keeps fewer of.
    let seen = (0..=10_000).map(|_| {
        let thread = banda_agents::model::ThreadId::new().to_string();
        (thread, json!(TurnId::new()))
    });
    let marks = json!({ "seen": seen.collect::<serde_json::Map<_, _>>() });
    let refused = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);

    // A newer window's marks are refused, not dropped unread (ADR 0096,
    // decision 8), so that window keeps them to send again.
    let (other, _) = world.finish(None, "hi there").await;
    let marks = json!({ "archived": [other], "pinned": [] });
    let refused = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);
    assert_eq!(world.listed(&other).await.archived, None);
}

/// #3425: a deleted Task leaves no Person's marks behind, so no Later of
/// it wakes once it is gone.
#[tokio::test]
async fn a_deleted_task_leaves_no_marks_and_its_later_never_comes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (task, _) = world.finish(None, "hello").await;
    let until = banda_kernel::now_ms() + 300;
    world.later(person, &task, Some(until)).await.unwrap();
    world.archive(person, &task, true).await.unwrap();
    world.delete(person, &task).await.unwrap();
    tokio::time::sleep(Duration::from_millis(800)).await;
    let woke = world.facts("thread.woke").await;
    assert!(
        !woke.iter().any(|fact| fact.payload["by"] == "time"),
        "{woke:?}"
    );
    let store = root
        .path()
        .join(".data/projects")
        .join(world.project.to_string());
    let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
    let rows: i64 = sql
        .query_row(
            "SELECT COUNT(*) FROM agents_views WHERE thread = ?1",
            [task.as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0, "no row of its marks is left");
}

/// #3425: a store whose marks were kept on the Task, as before, opens
/// with them as the marks of the Person each Task acts for, else of the
/// machine's owner; with one Person, as they were.
#[test]
fn the_marks_kept_on_a_task_before_are_its_persons_as_the_store_opens() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (read, _) = world.finish(None, "hello").await;
            let (put_off, _) = world.finish(None, "and you").await;
            world.read(world.person(), &read, None).await.unwrap();
            let pin = json!({ "thread": read, "pinned": true });
            world.call(world.person(), "agents.pin", pin).await.unwrap();
            world
                .later(world.person(), &put_off, Some(in_an_hour()))
                .await
                .unwrap();
            world.read(world.person(), &put_off, None).await.unwrap();
            world.unread(world.person(), &put_off).await.unwrap();
            let mut before = Vec::new();
            for task in [&read, &put_off] {
                let listed = world.listed(task).await;
                before.push((listed.seen, listed.later, listed.pinned));
            }
            (read, put_off, before)
        },
        |_, project, (_, put_off, _)| {
            // As an engine before #3425 kept them: on the Task's row. One
            // Task is a machine's word, which names no Person: the owner's.
            let store = root.path().join(".data/projects").join(project.to_string());
            let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
            sql.execute_batch(
                "UPDATE agents_threads SET
                     seen = (SELECT seen FROM agents_views WHERE thread = id),
                     later = (SELECT later FROM agents_views WHERE thread = id),
                     cleared_at = (SELECT cleared_at FROM agents_views WHERE thread = id),
                     pinned = (SELECT pinned FROM agents_views WHERE thread = id);
                 DELETE FROM agents_views;",
            )
            .unwrap();
            let machine = json!({ "kind": "machine", "id": uuid::Uuid::now_v7() }).to_string();
            sql.execute(
                "UPDATE agents_threads SET author = ?1 WHERE id = ?2",
                rusqlite::params![machine, put_off.as_str().unwrap()],
            )
            .unwrap();
        },
        async |world, (read, put_off, before)| {
            let mut after = Vec::new();
            for task in [&read, &put_off] {
                let listed = world.listed(task).await;
                after.push((listed.seen, listed.later, listed.pinned));
            }
            assert_eq!(after, before);
            assert!(before[0].0.is_some() && before[0].2.is_some(), "{before:?}");
            assert!(before[1].1.is_some(), "{before:?}");
            // What they took off by hand is theirs still: a window's old
            // seen moves nothing (#853).
            let turn = world.thread(&put_off).await.turns[0].id;
            let marks = json!({ "seen": { put_off.as_str().unwrap(): turn } });
            let moved = world.call(world.person(), "agents.import_marks", marks);
            assert_eq!(moved.await.unwrap()["count"], 0);
        },
    );
}
