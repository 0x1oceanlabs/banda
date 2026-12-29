use super::*;

/// `who` hands `task` of `world` on to `to`.
async fn hand(
    world: &World,
    who: Participant,
    task: &Value,
    to: &Value,
) -> Result<Value, banda_kernel::Refusal> {
    let ask = json!({ "task": task, "to": to });
    world.call(who, "agents.hand_on", ask).await
}

/// `who` has `arc` of `world` told of `tasks`.
async fn hear(
    world: &World,
    who: Participant,
    arc: &Value,
    tasks: &str,
) -> Result<Value, banda_kernel::Refusal> {
    let ask = json!({ "task": arc, "tasks": tasks });
    world.call(who, "agents.hear", ask).await
}

/// Who leads `task`, as its list says it.
async fn lead_of(world: &World, task: &Value) -> Value {
    json!(world.listed(task).await.parent)
}

/// Three Arcs of `world`: two told of the Tasks each leads, and one of none.
async fn three_arcs(world: &World) -> [Value; 3] {
    let mut arcs = Vec::new();
    for name in ["one", "two", "three"] {
        let (arc, _) = world.finish(None, name).await;
        arc_alone(world, &arc, None).await;
        arcs.push(arc);
    }
    asks(world, &arcs[0], json!({ "tasks": "person", "off": true })).await;
    for arc in &arcs[..2] {
        asks(world, arc, json!({ "tasks": "started" })).await;
    }
    arcs.try_into().unwrap()
}

/// A Task the Agent of `arc` started in `world` with `text`, and its Agent.
async fn led_by(world: &World, arc: &Value, text: &str) -> Value {
    let agent = agent_of(&world.thread(arc).await);
    let sent = world.write(agent, None, text).await.unwrap();
    sent["task"].clone()
}

/// ADR 0227, decision 8: a Task handed on while its Agent works goes on, and
/// its end is told the Arc that leads it now and no more the one that did. A
/// line in it says who does, and it stays so over a restart.
#[test]
fn a_task_handed_on_at_work_wakes_the_arc_it_went_to_alone() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()).config_in(tells_all(root.path())),
        async |world| {
            let person = world.person();
            let [one, two, _] = three_arcs(world).await;
            let (task, _) = world.finish(None, "look around").await;
            // At its Person's turn as it is handed on, and then again.
            hand(world, person, &task, &one).await.unwrap();
            world.until(&one, |v| woken_for(v, &task) == 1).await;
            world.finish(Some(&task), "again").await;
            world.until(&one, |v| woken_for(v, &task) == 2).await;

            let sent = world.send(Some(&task), "slow please, then on").await;
            // It stands as done until it is at work.
            world.until(&task, |v| ongoing(v, &sent["turn"])).await;
            hand(world, person, &task, &two).await.unwrap();
            hand(world, person, &task, &two).await.unwrap();
            let view = world.thread(&task).await;
            assert!(ongoing(&view, &sent["turn"]), "it goes on");
            let said = notices(&view);
            let lines = said
                .iter()
                .filter(|said| said.ends_with("leads this Task now."));
            assert_eq!(lines.count(), 2, "one of each Arc: {said:?}");
            assert_eq!(world.facts("thread.led").await.len(), 2);
            assert_eq!(lead_of(world, &task).await, two);

            world.ended(&sent).await;
            world.until(&two, |v| woken_for(v, &task) == 1).await;
            assert_eq!(woken_for(&world.thread(&one).await, &task), 2);
            [task, two]
        },
        async |world, [task, two]| {
            assert_eq!(lead_of(world, &task).await, two);
            let cards = json!({ "started": two });
            let cards = world.call(world.person(), "agents.cards", cards).await;
            assert!(cards.unwrap().to_string().contains(task.as_str().unwrap()));
        },
    );
}

/// An Agent hands on what its own Arc leads and nothing else: not a Task of
/// another Arc's, nor one that was its own till it handed it on. Nobody hands
/// one to a Task, to an Arc put away, or an Arc itself.
#[tokio::test]
async fn an_agent_hands_on_only_what_its_own_arc_leads() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let [one, two, three] = three_arcs(&world).await;
    let task = led_by(&world, &one, "look around").await;
    world.until(&one, settled(2)).await;
    let agents = [
        agent_of(&world.thread(&one).await),
        agent_of(&world.thread(&two).await),
    ];

    assert!(hand(&world, agents[1], &task, &two).await.is_err());
    assert_eq!(lead_of(&world, &task).await, one);
    hand(&world, agents[0], &task, &two).await.unwrap();
    assert!(hand(&world, agents[0], &task, &one).await.is_err());
    // It asked for no news, so none would come of the Task to it.
    let refused = hand(&world, agents[1], &task, &three).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    asks(&world, &three, json!({ "tasks": "started" })).await;
    hand(&world, agents[1], &task, &three).await.unwrap();
    assert_eq!(lead_of(&world, &task).await, three);

    let (other, _) = world.finish(None, "a Task").await;
    assert!(hand(&world, person, &task, &other).await.is_err());
    assert!(hand(&world, person, &one, &two).await.is_err());
    world.archive(person, &two, true).await.unwrap();
    assert!(hand(&world, person, &task, &two).await.is_err());
    // One its Person started is handed on by them too.
    hand(&world, person, &other, &one).await.unwrap();
    assert_eq!(lead_of(&world, &other).await, one);
}

/// An Arc's Agent hands on a Task it leads in another Project, to an Arc of
/// this one or of that.
#[tokio::test]
async fn an_agent_hands_on_a_task_of_another_project() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let [one, two, _] = three_arcs(&world).await;
    let (beside, _) = world.beside("Beside").await;
    let (task, _) = beside.finish(None, "there").await;
    hand(&beside, world.person(), &task, &one).await.unwrap();
    let agent = agent_of(&world.thread(&one).await);
    let there = json!({ "task": task, "to": two, "project": beside.project });
    let handed = world.by_pass(agent, "agents.hand_on", there);
    handed.await.unwrap();
    assert_eq!(lead_of(&beside, &task).await, two);
    // Not where that Project's Person lets no word of this one in.
    hand(&beside, world.person(), &task, &one).await.unwrap();
    let refuse = json!({ "project": world.project, "says": "refuse" });
    let says = beside.call(beside.person(), "agents.set_inbound", refuse);
    says.await.unwrap();
    let there = json!({ "task": task, "to": two, "project": beside.project });
    let refused = world.by_pass(agent, "agents.hand_on", there);
    assert!(refused.await.is_err());
    assert_eq!(lead_of(&beside, &task).await, one);
    let allow = json!({ "project": world.project, "says": null });
    let says = beside.call(beside.person(), "agents.set_inbound", allow);
    says.await.unwrap();
    hand(&beside, world.person(), &task, &two).await.unwrap();
    let back = json!({ "task": task, "to": one, "project": beside.project });
    let refused = world.by_pass(agent, "agents.hand_on", back);
    assert_eq!(refused.await.unwrap_err().code, Code::Forbidden);
}

/// ADR 0227, decision 8: its Person alone has an Arc told of every Task, once,
/// and not one in the Archive or a Task.
#[tokio::test]
async fn its_person_alone_has_an_arc_hear_of_every_task() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let [one, two, three] = three_arcs(&world).await;
    let agent = agent_of(&world.thread(&one).await);
    assert!(hear(&world, agent, &one, "person").await.is_err());
    hear(&world, person, &one, "person").await.unwrap();
    hear(&world, person, &one, "person").await.unwrap();
    assert_eq!(told_of(&world, &one).await, ["started", "person"]);
    let said = notices(&world.thread(&one).await);
    let told = said
        .iter()
        .filter(|said| said.starts_with("Told of every Task"));
    assert_eq!(told.count(), 1, "{said:?}");
    hear(&world, person, &three, "started").await.unwrap();
    assert_eq!(told_of(&world, &three).await, ["started"]);
    assert!(hear(&world, person, &three, "project").await.is_err());

    let (task, _) = world.finish(None, "a Task").await;
    assert!(hear(&world, person, &task, "person").await.is_err());
    world.archive(person, &two, true).await.unwrap();
    assert!(hear(&world, person, &two, "person").await.is_err());
}

/// A Task that asks as it is handed on is told the Arc it went to, which
/// hears of what it leads, though no turn of the Task ended since.
#[tokio::test]
async fn a_task_that_asks_is_told_the_arc_it_is_handed_on_to() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let [one, two, _] = three_arcs(&world).await;
    let task = led_by(&world, &one, "please ask first").await;
    world.until(&task, asking).await;
    world.until(&one, |v| woken_for(v, &task) == 1).await;
    hand(&world, world.person(), &task, &two).await.unwrap();
    world.until(&two, |v| woken_for(v, &task) == 1).await;
    assert_eq!(woken_for(&world.thread(&one).await, &task), 1);
}

/// A Task is handed on to an Arc on another machine, which is told of it as
/// it stands at its Person's turn, and of its next end.
#[tokio::test]
async fn a_task_is_handed_on_to_an_arc_on_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let person = on_arc.person();
    let (there, _) = on_mac.finish(None, "there").await;
    arc_alone(&on_mac, &there, None).await;
    asks(&on_mac, &there, json!({ "tasks": "person", "off": true })).await;
    asks(&on_mac, &there, json!({ "tasks": "started" })).await;

    let (task, _) = on_arc.finish(None, "here").await;
    hand(&on_arc, person, &task, &there).await.unwrap();
    assert_eq!(lead_of(&on_arc, &task).await, there);
    on_mac.until(&there, |v| woken_for(v, &task) == 1).await;
    on_arc.finish(Some(&task), "again").await;
    on_mac.until(&there, |v| woken_for(v, &task) == 2).await;
}

/// A Task goes to no Arc that nothing would wake for it: one of a Project
/// whose words the Task's own lets not in, nor, of a Task with an Arc's talk
/// in it, one of another Project.
#[tokio::test]
async fn a_task_goes_to_no_arc_that_would_hear_nothing_of_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let [one, two, three] = three_arcs(&world).await;
    let (beside, _) = world.beside("Beside").await;
    let (task, _) = beside.finish(None, "there").await;
    for (says, goes) in [(json!("refuse"), false), (Value::Null, true)] {
        let said = json!({ "project": world.project, "says": says });
        let said = beside.call(beside.person(), "agents.set_inbound", said);
        said.await.unwrap();
        let handed = hand(&beside, person, &task, &one).await;
        assert_eq!(handed.is_ok(), goes, "{handed:?}");
    }

    // One that was an Arc keeps its talk at home.
    let (far, _) = beside.finish(None, "far").await;
    arc_alone(&beside, &far, None).await;
    asks(&beside, &far, json!({ "tasks": "started" })).await;
    let back = json!({ "task": three, "arc": false });
    let back = arc_asked(&world, person, world.project, back);
    back.await.unwrap();
    let refused = hand(&world, person, &three, &far).await.unwrap_err();
    assert!(refused.message.contains("an Arc's talk"), "{refused:?}");
    hand(&world, person, &three, &two).await.unwrap();
}

/// A Task that waited for its Person before it was handed on is news to the
/// Arc it went to from then, as that one catches up, and to no other: of what
/// stood before an Arc asked it is told nothing.
#[tokio::test]
async fn a_task_is_news_to_the_arc_it_went_to_since_then() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let [one, two, _] = three_arcs(&world).await;
    let (task, _) = world.finish(None, "look around").await;
    let since = async |arc: &Value| {
        let all = world.call(person, "agents.at_turn", json!({ "arc": arc }));
        let all = all.await.unwrap();
        let mut all = all.as_array().unwrap().iter();
        let of = all.find(|one| one["task"] == task).unwrap();
        of["since"].as_i64().unwrap()
    };
    let stood = since(&two).await;
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    hand(&world, person, &task, &two).await.unwrap();
    assert!(since(&two).await >= stood + 20);
    assert_eq!(since(&one).await, stood);
}

/// An Arc told of every Task knew that one waits, or kept it as standing
/// before it asked: as it comes to lead it, it is told all the same, once.
#[tokio::test]
async fn an_arc_that_hears_of_all_is_told_of_a_waiting_task_it_leads_now() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let [one, _, three] = three_arcs(&world).await;
    let task = led_by(&world, &one, "please ask first").await;
    world.until(&task, asking).await;
    hear(&world, person, &three, "person").await.unwrap();
    // It heard of another since, so what stood before it asked is kept.
    let other = led_by(&world, &one, "please ask first").await;
    world.until(&three, |v| woken_for(v, &other) == 1).await;
    assert_eq!(woken_for(&world.thread(&three).await, &task), 0);
    hand(&world, person, &task, &three).await.unwrap();
    world.until(&three, |v| woken_for(v, &task) == 1).await;
    let more = led_by(&world, &one, "please ask first").await;
    world.until(&three, |v| woken_for(v, &more) == 1).await;
    assert_eq!(woken_for(&world.thread(&three).await, &task), 1);
}
