use super::*;

/// The place of `arc` among its Person's, as its list says it.
async fn place_of(world: &World, arc: &Value) -> Option<String> {
    world.listed(arc).await.place
}

/// `who` puts `arc` at `place`.
async fn put(
    world: &World,
    who: Participant,
    arc: &Value,
    place: &str,
) -> Result<Value, banda_kernel::Refusal> {
    let ask = json!({ "task": arc, "place": place });
    world.call(who, "agents.place_arc", ask).await
}

/// A new Arc started with its first message in `world`, as `arc` says.
async fn started(world: &World, arc: Value) -> Value {
    let first = json!({ "harness": world.harness, "text": "hello", "arc": arc });
    let sent = world.call(world.person(), "agents.send", first).await;
    let sent = sent.unwrap();
    world.ended(&sent).await;
    sent["task"].clone()
}

/// ADR 0227, decision 4: an Arc started or made while its Person has none is
/// told of every Task, and hears only what they chose for it; any other
/// starts with nothing, in another Project of the machine too. Taken off, it
/// does not come back as the engine starts, nor goes to another Arc.
#[test]
fn the_first_arc_is_told_of_every_task_and_no_other() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let named = json!({ "hears": [world.project] });
            let first = started(world, named).await;
            assert_eq!(told_of(world, &first).await, ["person"]);
            let hears = json!(world.listed(&first).await)["hears"].clone();
            assert_eq!(hears, json!({ "projects": [world.project] }));

            let second = started(world, json!({})).await;
            let (third, _) = world.finish(None, "third").await;
            arc_alone(world, &third, None).await;
            let (beside, _) = world.beside("Beside").await;
            let elsewhere = started(&beside, json!({})).await;
            assert!(told_of(world, &second).await.is_empty());
            assert!(told_of(world, &third).await.is_empty());
            assert!(told_of(&beside, &elsewhere).await.is_empty());

            asks(world, &first, json!({ "tasks": "person", "off": true })).await;
            [first, second, third]
        },
        async |world, arcs| {
            tokio::time::sleep(Duration::from_millis(500)).await;
            for arc in &arcs {
                assert_eq!(world.thread(arc).await.thread.kind, TaskKind::Arc);
                assert!(told_of(world, arc).await.is_empty());
            }
        },
    );
}

/// ADR 0227, decision 4: two first Arcs, each on a machine that knows of no
/// other, are both told of every Task. Where who starts one says that there
/// is another elsewhere, it is told of none.
#[tokio::test]
async fn two_first_arcs_on_two_machines_are_both_told_and_one_beside_another_is_not() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    to_mac.away.store(true, SeqCst);
    let one = started(&on_mac, json!({})).await;
    let hinted = started(&on_arc, json!({ "others": true })).await;
    assert_eq!(told_of(&on_mac, &one).await, ["person"]);
    assert!(told_of(&on_arc, &hinted).await.is_empty());

    // Put away, the one here is none listed: a Task made an Arc is first.
    let person = on_arc.person();
    on_arc.archive(person, &hinted, true).await.unwrap();
    let (first, _) = on_arc.finish(None, "made here").await;
    arc_alone(&on_arc, &first, None).await;
    assert_eq!(told_of(&on_arc, &first).await, ["person"]);

    // Both hear of one Task once the machines meet.
    to_mac.away.store(false, SeqCst);
    let (task, _) = on_mac.finish(None, "of either").await;
    on_mac.until(&one, |v| woken_for(v, &task) == 1).await;
    on_arc
        .until_within(Duration::from_secs(60), &first, |v| {
            woken_for(v, &task) == 1
        })
        .await;
}

/// ADR 0227, decision 2: any Arc is archived, deleted or turned back into a
/// Task, the first and the last too, and none is made in its place. The next
/// one its Person makes is their first again.
#[tokio::test]
async fn any_arc_goes_the_first_and_the_last_too_and_none_takes_its_place() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let first = started(&world, json!({})).await;
    let second = started(&world, json!({})).await;
    let third = started(&world, json!({})).await;

    world.archive(person, &first, true).await.unwrap();
    world.delete(person, &first).await.unwrap();
    let listed = world.threads().await.threads;
    assert!(listed.iter().all(|one| json!(one.thread.id) != first));
    arc_by(&world, person, world.project, &second, false)
        .await
        .unwrap();
    assert_eq!(world.thread(&second).await.thread.kind, TaskKind::Task);
    // The last: archived, back, and gone.
    world.archive(person, &third, true).await.unwrap();
    world.archive(person, &third, false).await.unwrap();
    assert!(
        told_of(&world, &third).await.is_empty(),
        "nothing given late"
    );
    world.archive(person, &third, true).await.unwrap();
    world.delete(person, &third).await.unwrap();
    let left = world.threads().await.threads;
    assert!(left.iter().all(|one| one.thread.kind == TaskKind::Task));

    let next = started(&world, json!({})).await;
    assert_eq!(told_of(&world, &next).await, ["person"]);
}

/// ADR 0227, decision 6: an Arc stands last as it is made, and where its
/// Person puts it from then on, over a restart, an archive and a move to
/// another Project. Turned back it has no place, and made again it is last.
#[test]
fn an_arc_keeps_the_place_its_person_gave_it() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let person = world.person();
            let first = started(world, json!({})).await;
            let second = started(world, json!({})).await;
            let (task, _) = world.finish(None, "a Task").await;
            assert_eq!(place_of(world, &task).await, None);
            let made = place_of(world, &first).await.unwrap();
            assert!(made < place_of(world, &second).await.unwrap());

            // Before the first, said as its kind is, once.
            let kinds = world.facts("thread.kind").await.len();
            put(world, person, &second, "08").await.unwrap();
            put(world, person, &second, "08").await.unwrap();
            assert_eq!(world.facts("thread.kind").await.len(), kinds + 1);
            // Hearing less, it stays there.
            let hears = json!({ "task": second, "arc": true, "hears": [world.project] });
            arc_asked(world, person, world.project, hears)
                .await
                .unwrap();
            [first, second]
        },
        async |world, [first, second]| {
            let person = world.person();
            assert_eq!(place_of(world, &second).await.as_deref(), Some("08"));
            world.archive(person, &second, true).await.unwrap();
            world.archive(person, &second, false).await.unwrap();
            assert_eq!(place_of(world, &second).await.as_deref(), Some("08"));
            let (beside, _) = world.beside("Beside").await;
            let moved = world.move_to(person, &second, beside.project);
            moved.await.unwrap();
            assert_eq!(place_of(&beside, &second).await.as_deref(), Some("08"));

            let before = place_of(world, &first).await.unwrap();
            for arc in [false, true] {
                arc_by(world, person, world.project, &first, arc)
                    .await
                    .unwrap();
                let place = place_of(world, &first).await;
                assert_eq!(place.is_some(), arc);
            }
            assert!(before < place_of(world, &first).await.unwrap());
        },
    );
}

/// A place is an Arc's alone, one that another fits before, and its own
/// Person's to give: they, and their Agents where they trust the Project.
#[tokio::test]
async fn a_place_is_given_to_an_arc_by_its_own_person_and_their_agents() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let arc = started(&world, json!({})).await;
    let (task, view) = world.finish(None, "a Task").await;
    for place in ["", "10", "1G", "zz"] {
        let refused = put(&world, person, &arc, place).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{place:?}: {refused:?}");
    }
    let refused = put(&world, person, &task, "1").await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let by_agent = json!({ "task": arc, "place": "1" });
    let placed = world.by_pass(agent_of(&view), "agents.place_arc", by_agent);
    placed.await.unwrap();
    assert_eq!(place_of(&world, &arc).await.as_deref(), Some("1"));
}

/// An Arc its Person archived for themselves alone (#3425) is none they
/// have listed: the next one, here or in another Project of the machine, is
/// their first (ADR 0227, decision 4). It is told as before, as it runs on
/// for the others in it.
#[tokio::test]
async fn an_arc_archived_for_its_person_alone_is_none_they_have_listed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (beside, _) = world.beside("Beside").await;
    let hide = async |world: &World, arc: &Value| {
        let mine = json!({ "thread": arc, "mine": true });
        let hid = world.call(world.person(), "agents.archive", mine).await;
        hid.unwrap();
    };
    let first = started(&world, json!({})).await;
    hide(&world, &first).await;
    let second = started(&beside, json!({})).await;
    assert_eq!(told_of(&beside, &second).await, ["person"]);
    hide(&beside, &second).await;
    let third = started(&world, json!({})).await;
    assert_eq!(told_of(&world, &third).await, ["person"]);
    assert_eq!(told_of(&world, &first).await, ["person"]);
}
