use super::*;

/// How many times `view`'s Agent was told that of its messages to `of`.
fn told_of(view: &ThreadView, of: &Value, how: &str) -> usize {
    let line = format!("Your message to Task {} {how}", of.as_str().unwrap());
    let says = notices(view).into_iter();
    says.filter(|said| said.starts_with(&line)).count()
}

#[tokio::test]
async fn an_agent_asks_a_task_on_another_machine_and_its_answer_comes_back() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // arc has no such Project: the message goes by the road, and B reads
    // it as from A's Task, of arc's Project, on arc.
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let sent = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    assert_eq!(sent["task"], b);
    assert!(sent.get("paused").is_none(), "{sent}");
    let view = on_mac.until(&b, settled(2)).await;
    let from = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    let from = from.expect("the message names the Task that wrote it");
    assert_eq!(
        (from.project, json!(from.thread)),
        (on_arc.project, a.clone())
    );
    assert_eq!(from.machine.as_deref(), Some("arc"));
    // Its answer comes back to A, on arc, once, and says the Mac.
    let view = on_arc.until(&a, settled(2)).await;
    let answerer = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    let answerer = answerer.expect("the answer names the Task that wrote it");
    assert_eq!(answerer.machine.as_deref(), Some("m1pro"));
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(on_arc.posted_answers(&a).await), 1);
}

/// The owner's other machines are open to the Agent of the owner's own
/// Task, once it has an answer of another Project's too, and closed to
/// that of one who is no member there, which that machine judges (ADR
/// 0179, decision 10; ADR 0166, decision 6, amended 2026-12-22): it gives
/// it no card and takes no message. An answer still goes back to the Task
/// there that asked.
#[tokio::test]
async fn only_the_owners_own_task_reads_and_asks_those_of_the_owners_other_machines() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    // Two, as one whose Person is no member stands as no one once read. The
    // news of a turn that ended reads it too, and may come late: theirs were
    // stopped, which is no news.
    let (c, of_c) = on_arc.at_work().await;
    let (d, of_d) = on_arc.at_work().await;
    for task in [&c, &d] {
        on_arc.rests(task).await;
    }
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let (sql, ann) = (store_of(arc.path()), Participant::Person(PersonId::new()));
    for task in [&c, &d] {
        began_by(&sql, task, &ann);
    }
    let everywhere = || json!({ "scope": "person" });
    let ask = || json!({ "thread": b, "project": on_mac.project, "text": "count" });

    let owners = agent_of(&va);
    for turns in [2, 3] {
        let read = on_arc.call(owners, "agents.tasks", everywhere());
        let read = read.await.unwrap();
        assert_eq!(read["elsewhere"][0]["task"], b, "{read}");
        assert!(read.get("withheld").is_none(), "{read}");
        on_arc.call(owners, "agents.send", ask()).await.unwrap();
        // Its answer is back: one not known here wrote in it.
        on_arc.until(&a, settled(turns)).await;
    }

    // The Mac was asked, and had nothing for her: no card, and it is
    // neither away nor said to keep any.
    let read = on_arc.call(of_c, "agents.tasks", everywhere());
    let read = read.await.unwrap();
    assert!(read.get("elsewhere").is_none(), "{read}");
    assert!(read.get("withheld").is_none(), "{read}");
    assert!(read.get("away").is_none(), "{read}");
    let refused = on_arc.call(of_d, "agents.send", ask()).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.contains("is no member of"), "{refused:?}");
    assert_eq!(on_mac.thread(&b).await.turns.len(), 3);

    // One of hers that nobody stopped, whose queue is not held, answers.
    let (asked, _) = on_arc.finish(None, "good day").await;
    began_by(&sql, &asked, &ann);
    let back = json!({ "thread": asked, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", back)
        .await
        .unwrap();
    on_mac.until(&b, settled(4)).await;
}

#[tokio::test]
async fn a_message_to_a_machine_away_waits_and_goes_as_it_answers() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, cut, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // The Mac is away: the Agent is told at once that its message waits.
    away.store(true, SeqCst);
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let sent = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let paused = sent["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("waits here up to 10 minutes"), "{sent}");
    // It comes back, and the answer of the first try is lost on the way:
    // the message goes again, arrives once, and A is told so.
    cut.store(true, SeqCst);
    away.store(false, SeqCst);
    on_mac.until(&b, settled(2)).await;
    let view = on_arc.until(&a, |view| {
        texts(view)
            .iter()
            .any(|said| said.contains("was delivered"))
    });
    view.await;
    assert!(!cut.load(SeqCst));
    let said = texts(&on_mac.thread(&b).await);
    let asked = said.iter().filter(|said| *said == "message: count");
    assert_eq!(asked.count(), 1, "{said:?}");
}

#[tokio::test]
async fn a_message_to_an_older_machine_is_held_until_it_is_updated_and_goes_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { older, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // The Mac's Banda is older: the Agent hears so at once, and that the
    // message is held, not lost, so it does not send it again.
    older.store(true, SeqCst);
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let sent = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let paused = sent["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("update Banda on m1pro"), "{sent}");
    assert!(
        paused.contains("held until m1pro is updated, and goes then"),
        "{sent}"
    );
    // Said again at the same version, it stays held.
    on_arc.kernel.machine_said("mac-key", "0.2690.0").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let said = texts(&on_mac.thread(&b).await);
    assert!(!said.contains(&"message: count".to_owned()), "{said:?}");
    // Updated, the Mac says another version: it goes, once, and A is told.
    older.store(false, SeqCst);
    on_arc.kernel.machine_said("mac-key", "0.2700.0").await;
    on_mac.until(&b, settled(2)).await;
    let delivered = |view: &ThreadView| {
        texts(view)
            .iter()
            .any(|said| said.contains("was delivered"))
    };
    on_arc.until(&a, delivered).await;
    let said = texts(&on_mac.thread(&b).await);
    let asked = said.iter().filter(|said| *said == "message: count");
    assert_eq!(asked.count(), 1, "{said:?}");
}

/// What `view`, a Task, was told by other Tasks' Agents, in order.
fn from_tasks(view: &ThreadView) -> Vec<String> {
    let told = |item: &Item| match &item.body {
        Body::Message {
            text,
            from: Some(_),
            ..
        } => Some(text.clone()),
        _ => None,
    };
    view.items.iter().filter_map(told).collect()
}

/// A message an Agent sends a Task while its earlier one to that Task
/// waits here for a machine away goes behind it, never before (#3048): it
/// takes no road of its own as that machine answers again, and the Task
/// there reads them as they were written. What the same Agent writes
/// another Task meanwhile, and what another Task writes that one, go at
/// once.
#[tokio::test]
async fn a_message_goes_behind_its_tasks_earlier_one_that_waits_for_a_machine_away() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (c, _) = home.finish(None, "good day").await;
    let (a, agent_a) = on_arc.at_work().await;
    let (other, agent_other) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    away.store(true, SeqCst);
    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let first = first.await.unwrap();
    let paused = first["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("waits here up to 10 minutes"), "{first}");
    assert_eq!(sent(&on_arc.thread(&a).await), ["sent to : first (Waits)"]);

    // The Mac answers again before the outbox tried the first once more:
    // the next one would arrive at once by the road, and waits behind.
    away.store(false, SeqCst);
    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    match second["paused"].as_str() {
        Some(paused) => assert_eq!(
            paused,
            "Your earlier message to that Task waits still: this one goes after it, and \
             Banda tells you how it went."
        ),
        // The outbox carried the first one meanwhile: nothing waits.
        None => assert_eq!(from_tasks(&on_mac.thread(&b).await).len(), 2),
    }
    // One to another Task is held back by nothing, nor is another Task's.
    let elsewhere = json!({ "thread": c, "project": home.project, "text": "third" });
    let third = on_arc.call(agent_a, "agents.tell", elsewhere);
    let third = third.await.unwrap();
    assert!(third.get("paused").is_none(), "{third}");
    let theirs = on_arc.call(agent_other, "agents.tell", tell("theirs"));
    let theirs = theirs.await.unwrap();
    assert!(theirs.get("paused").is_none(), "{theirs}");
    assert_eq!(sent(&on_arc.thread(&other).await).len(), 1);

    // Read once its turns ended: a message moves down as its turn starts.
    let view = on_mac.until_within(Duration::from_secs(30), &b, settled(4));
    let view = view.await;
    let ours: Vec<String> = (from_tasks(&view).into_iter())
        .filter(|text| text != "theirs")
        .collect();
    assert_eq!(ours, ["first", "second"]);
    on_arc.until(&a, sent_stand(3, "(Delivered)")).await;
    // Nothing waits now: the next one goes by the road again.
    let fourth = on_arc.call(agent_a, "agents.tell", tell("fourth"));
    let fourth = fourth.await.unwrap();
    assert!(fourth.get("paused").is_none(), "{fourth}");
}

/// A message whose Person was removed as it was on its way, and is one again
/// by now, is news for no turn as it arrives: its entry alone says it did.
#[tokio::test]
async fn a_message_stopped_on_its_way_is_told_of_in_its_entry_alone() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    for stopped in [false, true] {
        let (a, agent_a) = on_arc.at_work().await;
        to_mac.away.store(true, SeqCst);
        let tell = json!({ "thread": b, "project": on_mac.project, "text": "first" });
        let told = on_arc.call(agent_a, "agents.tell", tell).await.unwrap();
        assert!(told["paused"].is_string(), "{told}");
        let (stalls, came) = (to_mac.stalled.lock().await, to_mac.asked.load(SeqCst));
        to_mac.away.store(false, SeqCst);
        while to_mac.asked.load(SeqCst) == came {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        if stopped {
            by_hand(arc.path(), "UPDATE agents_queued SET stopped = 1");
        }
        drop(stalls);
        let view = on_arc.until(&a, sent_stand(1, "(Delivered)")).await;
        let news = says(&view, "Your message to the Task");
        assert_eq!(news, usize::from(!stopped), "{:?}", texts(&view));
    }
}

/// What waits for a Task of a machine away is counted in the list of the
/// Project whose Tasks sent it, by that Task, and no more as it goes
/// (#3188): how many wait for an Arc that is away (ADR 0187, decision 8).
#[tokio::test]
async fn a_list_counts_what_waits_for_a_task_of_a_machine_away_until_it_goes() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (c, _) = on_mac.finish(None, "good day").await;
    let (a, agent_a) = on_arc.at_work().await;
    let (d, agent_d) = on_arc.at_work().await;
    let tell =
        |to: &Value, text: &str| json!({ "thread": to, "project": on_mac.project, "text": text });
    let waiting = async || {
        let list = on_arc.call(on_arc.person(), "agents.tasks", json!({}));
        list.await.unwrap()["arcs"]["waiting"].clone()
    };
    assert_eq!(waiting().await, Value::Null);

    // Two Tasks write to B, one of them to C too, while the Mac is away.
    away.store(true, SeqCst);
    for (agent, to, text) in [
        (agent_a, &b, "first"),
        (agent_a, &b, "second"),
        (agent_d, &b, "theirs"),
        (agent_a, &c, "to C"),
    ] {
        let told = on_arc.call(agent, "agents.tell", tell(to, text));
        told.await.unwrap();
    }
    let counts = json!([{ "thread": b, "count": 3 }, { "thread": c, "count": 1 }]);
    assert_eq!(waiting().await, counts);

    away.store(false, SeqCst);
    let went = on_arc.until_within(Duration::from_secs(30), &a, sent_stand(3, "(Delivered)"));
    went.await;
    let went = on_arc.until_within(Duration::from_secs(30), &d, sent_stand(1, "(Delivered)"));
    went.await;
    assert_eq!(waiting().await, Value::Null);
}

/// Two messages of one Task to a Task on the Mac, the first held for its
/// older Banda and the second sent once the Mac was updated and had not
/// said so: by the road it would arrive at once, and by the outbox ahead
/// of the first, which holds back nothing while it is held. It waits
/// behind the first instead, as that one does (#3048; ADR 0183,
/// decision 5). The Task that wrote, and the one written to.
async fn two_for_an_older_mac(on_arc: &World, on_mac: &World, to_mac: &Switches) -> (Value, Value) {
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    to_mac.older.store(true, SeqCst);
    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let first = first.await.unwrap();
    let paused = first["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("held until m1pro is updated"), "{first}");
    // Refused twice: as it was sent, and as the outbox carried it, which
    // holds it. Until that run ends none of its key starts.
    for _ in 0..500 {
        if to_mac.refused.load(SeqCst) == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        to_mac.refused.load(SeqCst),
        2,
        "the outbox carried the first"
    );
    to_mac.older.store(false, SeqCst);
    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    let paused = second["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("this one goes after it"), "{second}");
    // Long enough for the outbox to carry the second, were it to.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(from_tasks(&on_mac.thread(&b).await), [""; 0]);
    assert_eq!(
        sent(&on_arc.thread(&a).await),
        ["sent to : first (Waits)", "sent to : second (Waits)"]
    );
    (a, b)
}

/// The Mac is in the network no more: neither of [`two_for_an_older_mac`]
/// goes, and their Task `a`, in `at` by now, hears so of each. Asked until
/// both ended, with a Mac that takes nothing: on a slow machine the second
/// may not have run yet, and is then held by itself, and let go at the
/// next round.
async fn mac_gone(on_arc: &World, to_mac: &Switches, at: &World, a: &Value) -> ThreadView {
    to_mac.older.store(true, SeqCst);
    let neither = sent_stand(2, "(Undelivered)");
    let mut view = at.thread(a).await;
    for _ in 0..1_000 {
        on_arc.kernel.others_are(&[]).await;
        view = at.thread(a).await;
        if neither(&view) {
            return view;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("both end: {:?}", sent(&view));
}

#[tokio::test]
async fn a_message_behind_one_held_for_an_older_banda_goes_after_it_once_it_is_updated() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, b) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;

    // The Mac says its new version: both go, as they were written.
    on_arc.kernel.machine_said("mac-key", "0.2700.0").await;
    on_arc.until(&a, sent_stand(2, "(Delivered)")).await;
    let view = on_mac.until_within(Duration::from_secs(30), &b, settled(3));
    assert_eq!(from_tasks(&view.await), ["first", "second"]);
}

#[tokio::test]
async fn a_message_behind_one_held_for_an_older_banda_is_not_delivered_with_it() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, b) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;

    let view = mac_gone(&on_arc, &to_mac, &on_arc, &a).await;
    let told = texts(&view).into_iter();
    let told = told.filter(|said| said.contains("was not delivered: the machine it was held for"));
    assert_eq!(told.count(), 2);
    assert_eq!(from_tasks(&on_mac.thread(&b).await), [""; 0]);
}

/// The first of [`two_for_an_older_mac`] is stopped, as it is once its
/// Person is removed.
fn stops_the_first(root: &Path) {
    let stopped = store_of(root).execute(
        "UPDATE agents_queued SET stopped = 1
         WHERE person IS NOT NULL AND at > 0
             AND rowid = (SELECT MIN(rowid) FROM agents_queued)",
        [],
    );
    assert_eq!(stopped.unwrap(), 1, "it says whose it is, and since when");
}

/// One of a member who was removed as it waited goes no more, and its entry
/// says why; the one behind it goes. So where its machine is gone instead,
/// and its Agent hears of the other alone (#5369).
#[tokio::test]
async fn a_message_stopped_as_its_person_was_removed_does_not_go() {
    let left = "the person it was for was removed from this machine";
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;
    stops_the_first(arc.path());
    let view = mac_gone(&on_arc, &to_mac, &on_arc, &a).await;
    assert_eq!(sent_why(&view).as_deref(), Some(left));
    let told = texts(&view).into_iter();
    let told = told.filter(|said| said.contains("was not delivered"));
    assert_eq!(told.count(), 1);

    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, b) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;
    stops_the_first(arc.path());
    on_arc.kernel.machine_said("mac-key", "0.2700.0").await;
    on_arc.until(&a, sent_stand(1, "(Delivered)")).await;
    let view = on_mac.until_within(Duration::from_secs(30), &b, settled(2));
    assert_eq!(from_tasks(&view.await), ["second"]);
    let view = on_arc.until(&a, sent_stand(1, "(Undelivered)")).await;
    assert_eq!(sent_why(&view).as_deref(), Some(left));
}

/// A row of `agents_queued` whose effect never ran here, as a Project
/// opened from its file keeps of a message that waited when it was
/// copied, holds back nothing (#3048): the next message of its key asks
/// once to wait behind it, the kernel holds nothing before it and counts
/// a try, and then it goes by itself and clears the row.
#[tokio::test]
async fn a_message_goes_past_a_row_left_by_one_that_never_ran_here() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    let store = project_data(arc.path()).join("project.sqlite3");
    let sql = rusqlite::Connection::open(store).unwrap();
    let key = format!(
        "ask:{}:{}:{}",
        a.as_str().unwrap(),
        on_mac.project,
        b.as_str().unwrap()
    );
    let left = sql.execute(
        "INSERT INTO agents_queued (id, key) VALUES (?1, ?2)",
        rusqlite::params![CommandId::new().to_string(), key],
    );
    assert_eq!(left.unwrap(), 1);
    drop(sql);

    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let first = first.await.unwrap();
    let paused = first["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("this one goes after it"), "{first}");
    on_arc.until(&a, sent_stand(1, "(Delivered)")).await;
    let view = on_mac.until(&b, settled(2)).await;
    assert_eq!(from_tasks(&view), ["first"]);
    // The row went with it: the next one takes the road.
    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    assert!(second.get("paused").is_none(), "{second}");
}

/// One whose answer was lost on the road waits in no outbox, though its
/// card stands as Waits: the next one to that Task goes by the road, as
/// ever (#3048).
#[tokio::test]
async fn a_message_that_may_have_arrived_holds_the_next_one_back_by_nothing() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { cut, .. }) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    cut.store(true, SeqCst);
    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let lost = first.await.unwrap_err();
    assert_eq!(lost.code, Code::MayHaveRun, "{lost:?}");
    assert_eq!(sent(&on_arc.thread(&a).await), ["sent to : first (Waits)"]);

    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    assert!(second.get("paused").is_none(), "{second}");
    let view = on_mac.until(&b, settled(3)).await;
    assert_eq!(from_tasks(&view), ["first", "second"]);
}

/// What an Agent asks or tells another Task shows in its own Task, and
/// Banda moves it on as it goes: its window hears each step (ADR 0166,
/// decision 11).
#[tokio::test]
async fn what_an_agent_sends_shows_in_its_task_as_it_goes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (b, _) = world.finish(None, "hi there").await;
    let (a, agent) = world.at_work().await;
    world.write(agent, Some(&b), "count").await.unwrap();
    let tell = json!({ "task": b, "text": "it is Monday" });
    world.call(agent, "agents.tell", tell).await.unwrap();

    let answered = |view: &ThreadView| {
        sent(view)
            .first()
            .is_some_and(|s| s.ends_with("(Answered)"))
    };
    let view = world.until(&a, answered).await;
    let told = "sent to hi there: it is Monday (Delivered)";
    assert_eq!(sent(&view), ["sent to hi there: count (Answered)", told]);
    // Of this Project, it names none.
    assert_eq!(
        (sent_to(&view).project, sent_to(&view).project_name),
        (None, None)
    );
    let facts = world.events_of(&a, "message.sent").await;
    let states: Vec<_> = facts.iter().map(|fact| fact["state"].clone()).collect();
    assert_eq!(states, ["delivered", "delivered", "answered"]);
    assert_eq!(facts[1]["tells"], json!(true));
    // Its Person's own message shows none, nor what a Task answers.
    let view = world.thread(&b).await;
    assert!(sent(&view).is_empty(), "{:?}", texts(&view));
}

/// To another Project, it names that Task as its Project does, and goes
/// from held to refused, or to let in and answered.
#[tokio::test]
async fn what_an_agent_sends_another_project_shows_held_then_refused_or_answered() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let open = |view: &ThreadView| {
        let asks = |item: &&Item| matches!(&item.body, Body::Question { state, .. } if *state == QuestionState::Open);
        view.items.iter().rev().find(asks).map(|item| item.id)
    };
    let answer = |item: ItemId, choice: &'static str| {
        let answer = json!({ "item": item, "choice": choice });
        home.call(home.person(), "agents.answer", answer)
    };
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });

    work.call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    let view = work.thread(&a).await;
    // Held, it names the Task's Project, not its title: a Project its
    // Person did not trust learns that once they let it in.
    assert_eq!(sent(&view), ["sent to : count (Held)"]);
    let to = sent_to(&view);
    assert_eq!(
        (to.project, to.project_name.as_deref()),
        (Some(home.project), Some("Home"))
    );
    let question = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&question).unwrap(), "refuse").await.unwrap();
    let refused = |view: &ThreadView| sent(view) == ["sent to : count (Refused)"];
    let view = work.until(&a, refused).await;
    let why = sent_why(&view);
    assert_eq!(why.as_deref(), Some("refused by its Person"));

    work.call(agent_a, "agents.send", ask).await.unwrap();
    let question = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&question).unwrap(), "in").await.unwrap();
    let answered = |view: &ThreadView| sent(view).get(1).is_some_and(|s| s.ends_with("(Answered)"));
    let view = work.until(&a, answered).await;
    // Let in, it is named.
    assert_eq!(sent(&view)[1], "sent to hi there: count (Answered)");
}

/// To a machine away, it waits, unnamed, and is named as it arrives.
#[tokio::test]
async fn what_an_agent_sends_a_machine_away_waits_and_is_named_as_it_arrives() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;

    away.store(true, SeqCst);
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let view = on_arc.thread(&a).await;
    assert_eq!(sent(&view), ["sent to : count (Waits)"]);
    away.store(false, SeqCst);
    let arrived = |view: &ThreadView| sent(view).first().is_some_and(|s| !s.ends_with("(Waits)"));
    let view = on_arc.until(&a, arrived).await;
    let to = sent_to(&view);
    assert_eq!(to.title, "hi there");
    assert_eq!(to.machine.as_deref(), Some("m1pro"));
    let answered = |view: &ThreadView| sent(view) == ["sent to hi there: count (Answered)"];
    on_arc.until(&a, answered).await;
}

/// A Task that moved, to another Project or to another machine's, while
/// its messages waited for a machine away hears how they went as that one
/// answers again (#3461): its entries say so, and its Agent is told of the
/// one that came to nothing. The answer of the other follows it there, to
/// another machine too (#3960).
#[tokio::test]
async fn a_task_that_moved_while_its_message_waited_hears_how_it_went() {
    for to_the_mac in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
        let (b, _) = on_mac.finish(None, "hi there").await;
        let (a, agent_a) = on_arc.at_work().await;

        away.store(true, SeqCst);
        let none = json!(banda_agents::model::ThreadId::new());
        for (to, text) in [(&b, "count"), (&none, "nobody")] {
            let ask = json!({ "thread": to, "project": on_mac.project, "text": text });
            on_arc.call(agent_a, "agents.send", ask).await.unwrap();
        }
        let home = rests_and_moves(&on_arc, &on_mac, &a, to_the_mac).await;

        away.store(false, SeqCst);
        let told = |view: &ThreadView| {
            sent_stand(1, "(Answered)")(view) && sent_stand(1, "(Undelivered)")(view)
        };
        let view = home.until(&a, told).await;
        // From a Task of the Mac: named, but where it is the Mac.
        let machine = (!to_the_mac).then(|| "m1pro".to_owned());
        assert_eq!(answered_from_machine(&view), Some(machine));
        told_once(&view, &none, "was not delivered. ");
    }
}

/// A Task that moved, to another Project or to another machine's, while
/// its message was on the road, not queued, hears how it went where it is
/// (#3960): its entries say so, and its Agent is told of the one that
/// came to nothing, once.
#[tokio::test]
async fn a_task_that_moved_while_its_message_was_on_the_road_hears_how_it_went() {
    for to_the_mac in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, Switches { stalled, .. }) = two_machines(arc.path(), mac.path()).await;
        let (b, _) = on_mac.finish(None, "hi there").await;
        let (a, agent_a) = on_arc.at_work().await;

        let stall = stalled.lock().await;
        let none = json!(banda_agents::model::ThreadId::new());
        let tell = |to: &Value| {
            let tell = json!({ "thread": to, "project": on_mac.project, "text": "noted" });
            on_arc.call(agent_a, "agents.tell", tell)
        };
        // Both on the road as the Task rests and moves; then the road
        // lets them go.
        let moves = async {
            on_arc.until(&a, sent_stand(2, "(Waits)")).await;
            let home = rests_and_moves(&on_arc, &on_mac, &a, to_the_mac).await;
            drop(stall);
            home
        };
        let (delivered, refused, home) = tokio::join!(tell(&b), tell(&none), moves);
        assert!(delivered.is_ok(), "{delivered:?}");
        assert!(refused.is_err(), "{refused:?}");
        let told = |view: &ThreadView| {
            sent_stand(1, "(Delivered)")(view) && sent_stand(1, "(Undelivered)")(view)
        };
        let view = home.until(&a, told).await;
        told_once(&view, &none, "was not delivered. ");
    }
}

/// And one that Task's Project refused, it hears as refused (#3960), not
/// as one not delivered; why stays on its entry (#3035).
#[tokio::test]
async fn a_task_that_moved_hears_a_refusal_on_the_road_as_one() {
    for to_the_mac in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, Switches { stalled, .. }) = two_machines(arc.path(), mac.path()).await;
        let (b, _) = on_mac.finish(None, "hi there").await;
        let refuse = json!({ "project": on_arc.project, "says": "refuse" });
        (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
            .await
            .unwrap();
        let (a, agent_a) = on_arc.at_work().await;

        let stall = stalled.lock().await;
        let tell = json!({ "thread": b, "project": on_mac.project, "text": "noted" });
        let moves = async {
            on_arc.until(&a, sent_stand(1, "(Waits)")).await;
            let home = rests_and_moves(&on_arc, &on_mac, &a, to_the_mac).await;
            drop(stall);
            home
        };
        let (refused, home) = tokio::join!(on_arc.call(agent_a, "agents.tell", tell), moves);
        assert!(refused.is_err(), "{refused:?}");
        let view = home.until(&a, sent_stand(1, "(Refused)")).await;
        told_once(&view, &b, "was refused. ");
    }
}

/// Banda's word for a machine away holds back no later word for the same
/// Task where it is now (#3960). Two messages of a Task are held on arc:
/// one it sent from the Mac, and one once it moved to arc. Refused while
/// the Mac is away, the second is told at once, and the first as the Mac
/// answers again.
#[tokio::test]
async fn bandas_word_for_a_machine_away_holds_back_none_for_the_task_elsewhere() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    for from in [&on_mac, &home] {
        let hold = json!({ "project": from.project, "says": "hold" });
        (on_arc.call(on_arc.person(), "agents.set_inbound", hold))
            .await
            .unwrap();
    }
    let (b, _) = on_arc.finish(None, "hi there").await;
    let (a, agent_a) = on_mac.at_work().await;
    let ask = json!({ "thread": b, "project": on_arc.project, "text": "count" });
    // Its Person says no to the one message held there.
    let refused = async || {
        let view = on_arc.until(&b, asking).await;
        (on_arc.answer(open_question(&view).unwrap().id, "refuse")).await;
    };

    on_mac
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    on_mac.rests(&a).await;
    move_across(&on_mac, &home, &a).await.unwrap();
    away.store(true, SeqCst);
    refused().await;
    home.call(agent_a, "agents.send", ask).await.unwrap();
    refused().await;

    let told = |view: &ThreadView| told_of(view, &b, "was refused");
    let view = home.until(&a, |view| told(view) == 1).await;
    assert!(sent_stand(1, "(Held)")(&view), "{:?}", sent(&view));
    away.store(false, SeqCst);
    let both = |view: &ThreadView| told(view) == 2 && sent_stand(1, "(Refused)")(view);
    home.until(&a, both).await;
}

/// An answer waiting for a machine away holds back no later answer for
/// the same Task where it is now (#4860): a Task of the Mac asks one of
/// arc, moves to arc and asks again. Answered while the Mac is away, it
/// reads the second answer at once, and the first as the Mac is back.
#[tokio::test]
async fn an_answer_for_a_machine_away_holds_back_none_for_the_task_elsewhere() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    let (b, _) = on_arc.at_work().await;
    let (a, agent_a) = on_mac.at_work().await;
    let ask = |text: &str| json!({ "thread": b, "project": on_arc.project, "text": text });
    on_mac
        .call(agent_a, "agents.send", ask("count"))
        .await
        .unwrap();
    on_mac.rests(&a).await;
    move_across(&on_mac, &home, &a).await.unwrap();
    home.call(agent_a, "agents.send", ask("again"))
        .await
        .unwrap();

    away.store(true, SeqCst);
    let wait = json!(on_arc.thread(&b).await.turns[0].id);
    on_arc.on_turn("agents.stop", &wait).await.unwrap();
    let resume = on_arc.call(on_arc.person(), "agents.resume", json!({ "thread": b }));
    resume.await.unwrap();
    on_arc.until(&b, settled(3)).await;
    let view = home.until(&a, |view| from_tasks(view).len() == 1).await;
    assert!(sent_stand(1, "(Delivered)")(&view), "{:?}", sent(&view));
    away.store(false, SeqCst);
    home.until(&a, |view| from_tasks(view).len() == 2).await;
}

/// What goes to a machine away waits a day where no one hears of one
/// given up (Roma, 2026-12-21, #3960, #4860); a message, whose sender
/// does, ten minutes, as a move's last word.
#[test]
fn what_no_one_hears_is_lost_waits_a_day_for_a_machine_away() {
    let agents = named("arc");
    let waits = |kind: &str, minutes: u64| {
        let tried = Retry::within(Duration::from_secs(minutes * 60))
            .waiting(Duration::from_secs(1), Duration::from_secs(60));
        assert_eq!(agents.retry(kind), tried, "{kind}");
    };
    for kind in [
        "answer-elsewhere",
        "answer-on",
        "ended-elsewhere",
        "said-elsewhere",
        "pointed-moved",
        "pointer-watch",
    ] {
        waits(kind, 24 * 60);
    }
    waits("ask-elsewhere", 10);
    waits("task.move-over", 10);
}

/// `a`, at work on arc with messages waiting, rests and moves to a
/// Project "Home" of the Mac, or of arc: that one, where they wait still.
async fn rests_and_moves(on_arc: &World, on_mac: &World, a: &Value, to_the_mac: bool) -> World {
    on_arc.rests(a).await;
    let home = if to_the_mac {
        let (home, _) = on_mac.beside("Home").await;
        move_across(on_arc, &home, a).await.unwrap();
        home
    } else {
        let (home, _) = on_arc.beside("Home").await;
        let goes = on_arc.move_to(on_arc.person(), a, home.project);
        goes.await.unwrap();
        home
    };
    let waits = sent(&home.thread(a).await);
    assert!(!waits.is_empty(), "{waits:?}");
    assert!(
        waits.iter().all(|said| said.ends_with("(Waits)")),
        "{waits:?}"
    );
    home
}

/// That `view`'s Agent was told once that its message to `of` came to
/// nothing, `how`.
fn told_once(view: &ThreadView, of: &Value, how: &str) {
    assert_eq!(told_of(view, of, how), 1, "{:?}", texts(view));
}

/// The machine an answer that `view`, a Task, was given names, if one is.
fn answered_from_machine(view: &ThreadView) -> Option<Option<String>> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Message {
            from: Some(from), ..
        } => Some(from.machine.clone()),
        _ => None,
    })
}

/// An answer follows its Task to another machine (#3960): a Task on arc
/// asks another Project's Task on arc, at work, and moves to the Mac
/// before the answer. The answer goes on from arc's outbox, not inside
/// the call that brought it, so it waits there while the Mac is away;
/// once the Mac answers again, the Task reads it there, from a Task on
/// arc.
#[tokio::test]
async fn an_answer_follows_its_task_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (other, _) = on_arc.beside("Other").await;
    let (c, _) = other.at_work().await;
    let (a, agent_a) = on_arc.at_work().await;
    let ask = json!({ "thread": c, "project": other.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    on_arc.rests(&a).await;
    let (home, _) = on_mac.beside("Home").await;
    move_across(&on_arc, &home, &a).await.unwrap();

    away.store(true, SeqCst);
    let wait = json!(other.thread(&c).await.turns[0].id);
    other.on_turn("agents.stop", &wait).await.unwrap();
    let resume = other.call(other.person(), "agents.resume", json!({ "thread": c }));
    resume.await.unwrap();
    let answered = |view: &ThreadView| answered_by(view).is_some();
    other.until(&c, settled(2)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !answered(&home.thread(&a).await),
        "nothing reaches a machine away"
    );
    away.store(false, SeqCst);
    let view = home.until_within(Duration::from_secs(30), &a, answered);
    let view = view.await;
    assert_eq!(answered_by(&view), Some(c.clone()));
    assert_eq!(answered_from_machine(&view), Some(Some("arc".to_owned())));
    assert!(sent_stand(1, "(Answered)")(&view), "{:?}", sent(&view));
}

/// Two Projects that each say a Task went to the other, as one opened
/// from an older file may, send its answer to and fro eight times at most
/// (`sent::hop`), not with no end: here one on arc and one on the Mac,
/// so the road counts each time.
#[tokio::test]
async fn an_answer_for_a_task_two_projects_say_went_to_each_other_stops() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac, to_arc) = two_machines_with(arc.path(), mac.path(), named).await;
    let (other, _) = on_arc.beside("Other").await;
    let (c, _) = other.at_work().await;
    let (a, agent_a) = on_arc.at_work().await;
    let ask = json!({ "thread": c, "project": other.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    on_arc.rests(&a).await;
    move_across(&on_arc, &on_mac, &a).await.unwrap();
    on_mac.archive(on_mac.person(), &a, true).await.unwrap();
    on_mac.delete(on_mac.person(), &a).await.unwrap();
    let store = (mac.path().join(".data/projects"))
        .join(on_mac.project.to_string())
        .join("project.sqlite3");
    let went_back = rusqlite::Connection::open(store).unwrap().execute(
        "INSERT INTO agents_left (thread, project, machine, at) VALUES (?1, ?2, 'arc', 0)",
        rusqlite::params![a.as_str().unwrap(), on_arc.project.to_string()],
    );
    assert_eq!(went_back.unwrap(), 1);

    let wait = json!(other.thread(&c).await.turns[0].id);
    other.on_turn("agents.stop", &wait).await.unwrap();
    let resume = other.call(other.person(), "agents.resume", json!({ "thread": c }));
    resume.await.unwrap();
    let brought = || to_mac.answers.load(SeqCst) + to_arc.answers.load(SeqCst);
    for _ in 0..500 {
        if brought() == 8 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(brought(), 8);
}

/// The other Tasks `view`, a Task, names, each by its title and machine:
/// those it sent to, and those whose messages it holds, in order.
fn others_named(view: &ThreadView) -> Vec<(String, Option<String>)> {
    let named = |item: &Item| match &item.body {
        Body::Sent { sent } => Some((sent.to.title.clone(), sent.to.machine.clone())),
        Body::Message {
            from: Some(from), ..
        } => Some((from.title.clone(), from.machine.clone())),
        _ => None,
    };
    view.items.iter().filter_map(named).collect()
}

/// A Task that moves to another machine names the Tasks it wrote to and
/// the one that wrote to it as that machine says them (#3960): one there
/// by no machine, and one of the machine it left by that one's name. A
/// move within a machine names them as they were.
#[tokio::test]
async fn a_task_that_moved_to_another_machine_names_others_as_that_one_does() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (other, _) = on_arc.beside("Other").await;
    let (b, view_b) = on_mac.finish(None, "hi there").await;
    let (c, _) = other.finish(None, "good day").await;
    let (a, view_a) = on_arc.finish(None, "hello").await;
    let tell = json!({ "thread": a, "project": on_arc.project, "text": "from b" });
    let told = on_mac.call(agent_of(&view_b), "agents.tell", tell);
    told.await.unwrap();
    on_arc.until(&a, settled(2)).await;
    // Sent in a turn, as its cards show what a turn sent.
    on_arc.send(Some(&a), "wait").await;
    let waits = |view: &ThreadView| texts(view).contains(&"message: Waiting.".to_owned());
    on_arc.until(&a, waits).await;
    for (to, project) in [(&b, on_mac.project), (&c, other.project)] {
        let tell = json!({ "thread": to, "project": project, "text": "noted" });
        on_arc
            .call(agent_of(&view_a), "agents.tell", tell)
            .await
            .unwrap();
    }
    let turn = json!(on_arc.thread(&a).await.turns.last().unwrap().id);
    on_arc.on_turn("agents.stop", &turn).await.unwrap();
    let mac_name = Some("m1pro".to_owned());
    let on_arc_names = vec![
        ("hi there".to_owned(), mac_name.clone()),
        ("hi there".to_owned(), mac_name.clone()),
        ("good day".to_owned(), None),
    ];
    let named = |view: &ThreadView| settled(3)(view) && others_named(view) == on_arc_names;
    on_arc.until(&a, named).await;

    let (beside, _) = on_arc.beside("Beside").await;
    on_arc
        .move_to(on_arc.person(), &a, beside.project)
        .await
        .unwrap();
    assert_eq!(others_named(&beside.thread(&a).await), on_arc_names);

    let (home, _) = on_mac.beside("Home").await;
    move_across_named(&beside, &home, &a, ["arc", "m1pro"])
        .await
        .unwrap();
    let on_mac_names = vec![
        ("hi there".to_owned(), None),
        ("hi there".to_owned(), None),
        ("good day".to_owned(), Some("arc".to_owned())),
    ];
    assert_eq!(others_named(&home.thread(&a).await), on_mac_names);
}

/// A card of what a Task sent a Task of its own Project names that
/// Project once the Task moved to another, and the machine it left once
/// it moved to another machine; moved back, it is of this Project again
/// (#3960).
#[tokio::test]
async fn a_card_to_a_task_of_its_project_names_that_project_once_it_moved() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (c, _) = on_arc.finish(None, "good day").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = json!({ "thread": c, "project": on_arc.project, "text": "noted" });
    on_arc.call(agent_a, "agents.tell", tell).await.unwrap();
    on_arc.rests(&a).await;
    assert_eq!(sent_named(&on_arc.thread(&a).await), [(None, None)]);

    let work = Some("Work".to_owned());
    let (beside, _) = on_arc.beside("Beside").await;
    (on_arc.move_to(on_arc.person(), &a, beside.project))
        .await
        .unwrap();
    assert_eq!(sent_named(&beside.thread(&a).await), [(work.clone(), None)]);
    (beside.move_to(beside.person(), &a, on_arc.project))
        .await
        .unwrap();
    assert_eq!(sent_named(&on_arc.thread(&a).await), [(None, None)]);

    let (home, _) = on_mac.beside("Home").await;
    move_across_named(&on_arc, &home, &a, ["arc", "m1pro"])
        .await
        .unwrap();
    let arc_name = Some("arc".to_owned());
    assert_eq!(sent_named(&home.thread(&a).await), [(work, arc_name)]);
    move_across_named(&home, &on_arc, &a, ["m1pro", "arc"])
        .await
        .unwrap();
    assert_eq!(sent_named(&on_arc.thread(&a).await), [(None, None)]);
}

/// The Question of a word held for its Person's yes names its sender's
/// machine as the machine its Task moved to says it (#3960): the one it
/// left by its name, and none once it is back on the sender's.
#[tokio::test]
async fn a_held_words_question_names_its_sender_as_the_machine_its_task_moved_to_does() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_mac.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (_, agent_a) = on_mac.at_work().await;
    let trust = json!({ "project": on_mac.project, "trusted": false });
    let untrusts = on_mac.call_in(None, on_mac.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    on_mac.call(agent_a, "agents.send", ask).await.unwrap();
    let title = |view: &ThreadView| match &open_question(view).unwrap().body {
        Body::Question { title, .. } => title.clone(),
        _ => panic!("a Question"),
    };
    let here = title(&home.until(&b, asking).await);
    assert!(here.contains("in Work, a Project"), "{here}");

    move_across_named(&home, &on_arc, &b, ["m1pro", "arc"])
        .await
        .unwrap();
    let there = title(&on_arc.until(&b, asking).await);
    assert_eq!(there, here.replace("in Work,", "in Work on m1pro,"));
    move_across_named(&on_arc, &home, &b, ["arc", "m1pro"])
        .await
        .unwrap();
    assert_eq!(title(&home.until(&b, asking).await), here);
}

/// And so where they come to nothing here, as the machine they were held
/// for left the network: `queued::settle`, not `carry`.
#[tokio::test]
async fn a_task_that_moved_hears_of_its_messages_for_a_machine_that_left() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;
    on_arc.rests(&a).await;
    let (home, _) = on_arc.beside("Home").await;
    let goes = on_arc.move_to(on_arc.person(), &a, home.project);
    goes.await.unwrap();

    let view = mac_gone(&on_arc, &to_mac, &home, &a).await;
    let told = notices(&view);
    let told = told
        .iter()
        .filter(|said| said.contains(" was not delivered. "));
    assert_eq!(told.count(), 2, "{:?}", texts(&view));
    let why = sent_why(&view).unwrap();
    assert!(why.contains("the machine it was held for"), "{why}");
}

/// Between machines, a message from a Project not trusted is held as on
/// one, by the sending machine's word that it is not (Roma, 2026-12-08):
/// its Question says the machine it came from, and once let in, its answer
/// goes back there.
#[tokio::test]
async fn a_message_from_another_machine_not_trusted_is_held_and_says_its_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);
    let trust = json!({ "project": on_arc.project, "trusted": false });
    let untrusts = on_arc.call_in(None, on_arc.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let held = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    assert_eq!(held["held"], json!(true), "{held}");
    let asks = |item: &&Item| matches!(&item.body, Body::Question { state, .. } if *state == QuestionState::Open);
    let view = on_mac
        .until(&b, |view| view.items.iter().any(|item| asks(&item)))
        .await;
    let question = view.items.iter().rev().find(asks).unwrap();
    let Body::Question { title, .. } = &question.body else {
        panic!("a Question")
    };
    assert!(title.contains("in Work on arc, a Project"), "{title}");

    // Let in, it runs on the Mac, and its answer comes back to arc.
    let answer = json!({ "item": question.id, "choice": "in" });
    (on_mac.call(on_mac.person(), "agents.answer", answer))
        .await
        .unwrap();
    on_mac.until(&b, settled(2)).await;
    on_arc.until(&a, settled(2)).await;
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(on_arc.posted_answers(&a).await), 1);
}

/// A message between two Projects of one machine says no machine, though
/// the machine has a name.
#[tokio::test]
async fn a_message_held_on_its_own_machine_says_no_machine() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let named = banda_kernel::Named {
        name: "arc".into(),
        icon: "laptop".into(),
    };
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".into(),
        facts: "# Banda",
        named: Some(tokio::sync::watch::channel(named).1),
    };
    let agents = Agents::new(harnesses()).piped(pipe);
    let work = World::open_with(root.path(), owner, agents).await;
    let work = World::in_a_project(work, owner, "fake").await;
    let (home, _) = work.beside("Home").await;
    let (_, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": work.project, "trusted": false });
    (work.call_in(None, work.person(), "projects.trust", trust))
        .await
        .unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let held = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    assert_eq!(held["held"], json!(true), "{held}");
    let asks = |item: &&Item| matches!(&item.body, Body::Question { .. });
    let view = home
        .until(&b, |view| view.items.iter().any(|item| asks(&item)))
        .await;
    let Body::Question { title, .. } = &view.items.iter().find(asks).unwrap().body else {
        panic!("a Question")
    };
    assert!(title.contains("in Work, a Project"), "{title}");
}

/// An Agent finds the Tasks of its Person's other machines with
/// `tasks(scope: person)`: each card says its machine, and none comes
/// from a machine away.
#[tokio::test]
async fn an_agent_finds_the_tasks_of_the_other_machines() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (_, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);
    let scope = json!({ "scope": "person" });

    let listed = on_arc
        .call(agent_a, "agents.tasks", scope.clone())
        .await
        .unwrap();
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    assert_eq!(cards[0]["task"], b);
    assert_eq!(cards[0]["project"], json!(on_mac.project));
    assert_eq!(cards[0]["machine"], "m1pro");
    // The card is how it finds the Task it asks, there too.
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();

    away.store(true, SeqCst);
    let listed = on_arc.call(agent_a, "agents.tasks", scope).await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
}

/// Arc's question, "what waits for me?" (#3071): `tasks` with `waits`
/// finds a Task that waits on another machine behind more than 50 newer
/// ones, and says which machine did not answer whole: one whose Banda
/// sends its latest, from before `waits`, and one away.
#[tokio::test]
async fn what_waits_is_found_on_every_machine_and_one_that_did_not_answer_whole_is_named() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, older, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let agent_a = agent_of(&va);
    let (b, _) = on_mac.finish(None, "hi there").await;
    for n in 0..51 {
        let (seen, _) = on_mac.finish(None, &format!("seen {n}")).await;
        let read = json!({ "thread": seen });
        on_mac
            .call(on_mac.person(), "agents.read", read)
            .await
            .unwrap();
    }
    let waits = json!({ "scope": "person", "waits": true });

    let listed = on_arc.call(agent_a, "agents.tasks", waits.clone());
    let listed = listed.await.unwrap();
    assert_eq!(listed["tasks"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["tasks"][0]["id"], a);
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    assert_eq!(cards[0]["task"], b);
    assert_eq!(cards[0]["machine"], "m1pro");
    assert_eq!(
        whatever_since(&cards[0]["stands"]),
        json!({ "stand": "turn", "calls": "done" })
    );
    assert!(listed.get("away").is_none(), "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // Without `waits`, the latest 50, and it is behind them.
    let scope = json!({ "scope": "person" });
    let latest = on_arc.call(agent_a, "agents.tasks", scope).await.unwrap();
    let latest = latest["elsewhere"].as_array().unwrap();
    assert_eq!(latest.len(), 50);
    assert!(latest.iter().all(|card| card["task"] != b));

    // A Banda from before `waits` sends its latest: what waits there may
    // be missing, and the list says so.
    older.store(true, SeqCst);
    let listed = on_arc.call(agent_a, "agents.tasks", waits.clone());
    let listed = listed.await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    assert_eq!(listed["partly"], json!(["m1pro"]));
    older.store(false, SeqCst);
    // One away gave nothing: named so, not as one where nothing waits.
    away.store(true, SeqCst);
    let listed = on_arc.call(agent_a, "agents.tasks", waits).await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    assert_eq!(listed["away"], json!(["m1pro"]));
    assert!(listed.get("partly").is_none(), "{listed}");
    away.store(false, SeqCst);
    // Pinned, it is there besides them: no count cuts it (#3279).
    let pin = json!({ "thread": b, "pinned": true });
    (on_mac.call(on_mac.person(), "agents.pin", pin).await).unwrap();
    let scope = json!({ "scope": "person" });
    let latest = on_arc.call(agent_a, "agents.tasks", scope).await.unwrap();
    let latest = latest["elsewhere"].as_array().unwrap();
    assert_eq!(latest.len(), 51);
    assert_eq!(latest[50]["task"], b);
}

/// One Task tells a Task of another machine, and waits for a turn of it
/// to end: the news comes back across the network too.
#[tokio::test]
async fn an_agent_tells_and_waits_for_a_task_on_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    let wait = json!({ "task": b, "project": on_mac.project });
    let waits = on_arc.call(agent_a, "agents.wait", wait).await.unwrap();
    assert_eq!(waits, json!({ "goes_on": false }));
    let tell = json!({ "thread": b, "project": on_mac.project, "text": "note this" });
    let told = on_arc.call(agent_a, "agents.tell", tell).await.unwrap();
    assert_eq!(told["task"], b, "{told}");
    // B takes it in a turn of its own, and as that turn ends, A hears so.
    on_mac.until(&b, settled(2)).await;
    let told = on_arc.until(&a, settled(2)).await;
    let news = agent_reads(&told).first().cloned();
    let news = news.expect("Banda's line is in the Task");
    assert!(news.starts_with("Task \"hi there\""), "{news}");
}
