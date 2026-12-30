use super::*;

/// Every Arc that asked is told, on this machine and on another; while that
/// one is away nothing changes for this one, and it catches up as the two
/// meet again (ADR 0220, decision 2).
#[tokio::test]
async fn an_arc_on_another_machine_is_woken_and_none_speaks_for_it_while_it_is_away() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    // The first Arc is told of every Task.
    let (all, _) = home.finish(None, "all of it").await;
    let (naming, _) = on_mac.finish(None, "arc's work").await;
    make_arc(&home, &all, None).await;
    make_arc(&on_mac, &naming, Some(vec![on_arc.project])).await;

    // A Task on arc wakes both: the first one, and the Mac's that asked for
    // its Project's.
    let (first, _) = on_arc.finish(None, "first").await;
    on_mac.until(&naming, |v| woken_for(v, &first) == 1).await;
    home.until(&all, |v| woken_for(v, &first) == 1).await;

    // With the Mac away, the first one is told as before, and the other as
    // it is back.
    away.store(true, SeqCst);
    let (second, _) = on_arc.finish(None, "second").await;
    home.until(&all, |v| woken_for(v, &second) == 1).await;
    away.store(false, SeqCst);
    met_again(&on_mac).await;
    let view = on_mac
        .until(&naming, |v| !caught_up_back(v).is_empty())
        .await;
    assert!(lines_of(&view).contains(&second), "{:?}", lines_of(&view));
    assert_eq!(woken_for(&home.thread(&all).await, &second), 1);
}

/// #5560: an Arc whose machine answers is told with no wait for one whose
/// machine does not, whichever of the two was read first.
#[tokio::test]
async fn an_arc_is_told_while_the_word_to_another_still_waits_on_the_road() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac, to_arc) = both_ways(arc.path(), mac.path()).await;
    let (beside, _) = on_mac.beside("Beside").await;
    let (one, _) = on_mac.finish(None, "one").await;
    let (other, _) = beside.finish(None, "other").await;
    make_arc(&on_mac, &one, Some(vec![on_arc.project])).await;
    make_arc(&beside, &other, Some(vec![on_arc.project])).await;
    // An Arc made now also reads what stands at arc, some moment later: it
    // finds no road there, so a wake alone tells the two.
    to_arc.away.store(true, SeqCst);

    let (one, other) = ((&on_mac, &one), (&beside, &other));
    for (slow, hears) in [(one, other), (other, one)] {
        let road = to_mac.stalled.lock().await;
        *to_mac.slow.lock().unwrap() = Some(slow.0.project);
        let (task, _) = on_arc.finish(None, "came").await;
        hears.0.until(hears.1, |v| woken_for(v, &task) == 1).await;
        assert_eq!(woken_for(&slow.0.thread(slow.1).await, &task), 0);
        // The other is told too, once its road goes on.
        drop(road);
        slow.0.until(slow.1, |v| woken_for(v, &task) == 1).await;
    }
}

/// A Task wakes the owner's Arcs on their other machines where the owner
/// began it, whoever wrote in it since, and none of them where Ann, who is
/// no member there, began it.
#[tokio::test]
async fn an_arc_on_another_machine_hears_of_the_owners_tasks_and_of_no_other_persons() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (all, _) = on_mac.finish(None, "all of it").await;
    make_arc(&on_mac, &all, None).await;
    let (shared, _) = on_arc.finish(None, "shared").await;
    on_mac.until(&all, |v| woken_for(v, &shared) == 1).await;

    // Hers, which she began before its first turn ends.
    let sent = on_arc.send(None, "slow please, hers").await;
    let hers = &sent["task"];
    let ann = Participant::Person(PersonId::new());
    began_by(&store_of(arc.path()), hers, &ann);
    let view = on_arc.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));

    // The owner's, though Ann wrote in it: no Arc is on this machine, so
    // this one is all who could hear of it.
    // Not read again: its facts say the owner wrote it, as a checkpoint
    // would find (`World::checkpoint`).
    on_arc.another_wrote(arc.path(), &shared);
    on_arc.send(Some(&shared), "again").await;
    on_mac.until(&all, |v| woken_for(v, &shared) == 2).await;
    assert_eq!(woken_for(&on_mac.thread(&all).await, hers), 0);
}

/// #4580: a Task on the Mac came to its Person's turn before they had an
/// Arc, so the Mac's engine read none and kept that. The Arc then made on
/// arc catches up there, quietly, which makes the Mac read the Arcs again:
/// the Task's next turn wakes it, not ten minutes later.
#[tokio::test]
async fn a_first_arc_made_on_one_machine_is_woken_by_the_others_next_turn() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (task, _) = on_mac.finish(None, "before any Arc").await;
    let (all, _) = on_arc.finish(None, "all of it").await;
    make_arc(&on_arc, &all, None).await;
    // The catch-up's read reaches the Mac a moment after: a turn ended
    // before it wakes no one, the next does. Within a minute, as `until`
    // gives a slow runner (#3543).
    for _ in 0..30 {
        on_mac.finish(Some(&task), "again").await;
        for _ in 0..100 {
            if woken_for(&on_arc.thread(&all).await, &task) > 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    panic!("the Arc on arc was never woken by the Mac's Task");
}

/// #4606: an Arc on the Mac that changes what it hears, is archived,
/// brought back or turned back into a Task is read so on arc at once, not
/// ten minutes later: its quiet catch-up's read makes arc read the Arcs
/// again. A Task on arc then wakes the Arc that hears it now.
#[tokio::test]
async fn an_arc_changed_on_one_machine_is_read_so_on_the_others_at_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    // As in the test above: the first Arc hears all, and is read again.
    let (all, _) = home.finish(None, "all of it").await;
    let (naming, _) = on_mac.finish(None, "arc's work").await;
    make_arc(&home, &all, None).await;
    make_arc(&on_mac, &naming, Some(vec![on_arc.project])).await;
    make_arc(&home, &all, None).await;
    let names = |hears: ProjectId| make_arc(&on_mac, &naming, Some(vec![hears]));
    let (to_all, to_naming) = ((&home, &all), (&on_mac, &naming));
    wakes_soon(&on_arc, to_naming, "first").await;

    names(on_mac.project).await;
    wakes_soon(&on_arc, to_all, "it stopped hearing arc's").await;
    names(on_arc.project).await;
    wakes_soon(&on_arc, to_naming, "it hears arc's again").await;

    // Not while the turn its wake opened works, which archives nothing.
    let rests = |v: &ThreadView| v.turns.iter().all(|t| !ongoing(v, &json!(t.id)));
    on_mac.until(&naming, rests).await;
    let archive = |archived| on_mac.archive(on_mac.person(), &naming, archived);
    archive(true).await.unwrap();
    wakes_soon(&on_arc, to_all, "it is archived").await;
    archive(false).await.unwrap();
    wakes_soon(&on_arc, to_naming, "it is back").await;

    let back = json!({ "task": naming, "arc": false });
    let person = on_mac.person();
    arc_asked(&on_mac, person, on_mac.project, back)
        .await
        .unwrap();
    wakes_soon(&on_arc, to_all, "it is a Task again").await;
}

/// A new Task of `from`, its turn ended again and again, wakes the Arc
/// `arc` of `at` within a minute, as `until` gives a slow runner (#3543):
/// a turn that ended before the Arcs were read again may wake another.
async fn wakes_soon(from: &World, (at, arc): (&World, &Value), says: &str) {
    let (task, _) = from.finish(None, says).await;
    for _ in 0..30 {
        for _ in 0..100 {
            if woken_for(&at.thread(arc).await, &task) > 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        from.finish(Some(&task), "again").await;
    }
    panic!("{says}: the Arc was never woken by the Task");
}

/// What `scope: person` catch-ups told `view`'s Arc.
fn caught_up(view: &ThreadView) -> Vec<String> {
    let said = agent_reads(view).into_iter();
    said.filter(|said| said.contains("While Banda was off here"))
        .collect()
}

/// What catch-ups told `view`'s Arc as a machine was met again (#3170).
fn caught_up_back(view: &ThreadView) -> Vec<String> {
    let said = agent_reads(view).into_iter();
    said.filter(|said| said.contains("did not reach each other"))
        .collect()
}

/// The network of `world`'s machine says it met another again, as its
/// round does once one it did not meet answers.
pub(super) async fn met_again(world: &World) {
    let said = json!({ "subject": "a machine of the network" });
    let answer = world.call_in(None, world.person(), "network.say", said);
    answer.await.unwrap();
}

#[tokio::test]
async fn an_arc_catches_up_once_as_a_machine_is_met_again_under_its_running_engine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_mac.beside("Home").await;
    let (arc_task, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc_task, None).await;
    let to = json!({ "tasks": "person", "to": "say what came" });
    asks(&home, &arc_task, to).await;
    // What it asked for is read once more as it becomes main.
    tokio::time::sleep(Duration::from_millis(500)).await;
    // The road to the Mac is away as a Task of arc comes to its turn: no
    // wake reaches the Arc, and none comes as the road is back.
    to_mac.away.store(true, SeqCst);
    let (there, _) = on_arc.finish(None, "there").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    to_mac.away.store(false, SeqCst);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let view = home.thread(&arc_task).await;
    assert_eq!(woken_for(&view, &there), 0);
    assert!(caught_up_back(&view).is_empty());

    // The Mac's network meets arc again: the Arc is told once, with no
    // restart, in words that say why.
    met_again(&on_mac).await;
    let view = home
        .until(&arc_task, |v| !caught_up_back(v).is_empty())
        .await;
    let told = caught_up_back(&view);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("1 of your Person's Tasks"), "{told:?}");
    let meant = told[0].ends_with("You meant to: say what came.");
    assert!(meant, "{told:?}");
    // Its Person reads it in words of their own, with no ID (#4581).
    let theirs = "While your machines did not reach each other, a Task of yours came to your turn.";
    assert!(
        notices(&view).iter().any(|said| said == theirs),
        "{:?}",
        notices(&view)
    );
    assert!(caught_up(&view).is_empty(), "no start's words");
    // Of one Task, it says which, as a wake does (#4613).
    assert!(lines_of(&view).contains(&there), "{:?}", lines_of(&view));

    // Met again with nothing new, it is told nothing more.
    met_again(&on_mac).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(caught_up_back(&home.thread(&arc_task).await).len(), 1);
}

/// An Arc made while a machine was away is not told, as it is met, of what
/// stood there before it was an Arc, but of what came since (#4778).
#[tokio::test]
async fn an_arc_made_while_a_machine_was_away_is_told_only_of_what_came_there_since() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = |name: &str| {
        let root = if name == "arc" {
            arc.path()
        } else {
            mac.path()
        };
        named(name).config_in(tells_all(root))
    };
    let (on_arc, on_mac, to_mac, to_arc) = two_machines_with(arc.path(), mac.path(), agents).await;
    let (home, _) = on_mac.beside("Home").await;
    let (arc_task, _) = home.finish(None, "keep it all in view").await;
    let (before, _) = on_arc.finish(None, "before").await;
    let away = |away| [&to_mac, &to_arc].map(|road| road.away.store(away, SeqCst));
    away(true);
    // How long it stood is said by the machine it is on: the two seconds
    // hold it well before the Arc, however long the answer takes.
    tokio::time::sleep(Duration::from_secs(2)).await;
    make_arc(&home, &arc_task, None).await;
    let (since, _) = on_arc.finish(None, "since").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(caught_up_back(&home.thread(&arc_task).await).is_empty());

    away(false);
    met_again(&on_mac).await;
    let view = home
        .until(&arc_task, |v| !caught_up_back(v).is_empty())
        .await;
    let told = caught_up_back(&view);
    assert!(told[0].contains("1 of your Person's Tasks"), "{told:?}");
    let lines = lines_of(&view);
    assert!(lines.contains(&since), "{lines:?}");
    assert!(!lines.contains(&before), "{lines:?}");
}

/// An Arc that moved to another Project of its machine is told there at once
/// of the next Task, though the Arcs were read just before; and no more of
/// what it was told where it was.
#[tokio::test]
async fn an_arc_moved_to_another_project_is_told_there_at_once() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = work.finish(None, "keep it all in view").await;
    make_arc(&work, &arc, None).await;
    let (before, _) = work.finish(None, "before").await;
    work.until(&arc, |v| woken_for(v, &before) == 1).await;
    let ended = |v: &ThreadView| v.turns.iter().all(|t| t.state == TurnState::Done);
    work.until(&arc, ended).await;

    work.move_to(work.person(), &arc, home.project)
        .await
        .unwrap();
    // No carrier is here to say the move's last word, which has it catch up.
    through(root.path(), &home).await;
    let (after, _) = work.finish(None, "after").await;
    home.until(&arc, |v| lines_of(v).contains(&after)).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let view = home.thread(&arc).await;
    let told = |task: &Value| lines_of(&view).iter().filter(|of| *of == task).count();
    assert_eq!((told(&before), told(&after)), (1, 1));
}

/// One its Person archived for themselves alone brings what waited for it to
/// the Project it moves to, and opens no turn there.
#[tokio::test]
async fn an_arc_its_person_hid_moves_with_what_waited_and_opens_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let me = work.person();
    let (arc, _) = work.finish(None, "keep it all in view").await;
    make_arc(&work, &arc, None).await;
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({ "subject": pull, "thread": arc, "waits": true });
    work.call(me, "pulls.say", wait).await.unwrap();
    let soon = Some(in_an_hour());
    work.later(me, &arc, soon).await.unwrap();
    let news = json!({ "subject": pull, "notice": "Update on #7: merged." });
    work.call(me, "pulls.say", news).await.unwrap();
    work.until(&arc, |v| says(v, "Update on #7") == 1).await;
    let mine = json!({ "thread": arc, "mine": true });
    work.call(me, "agents.archive", mine).await.unwrap();
    let had = work.thread(&arc).await.turns.len();

    work.move_to(me, &arc, home.project).await.unwrap();
    through(root.path(), &home).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let view = home.thread(&arc).await;
    assert_eq!(
        (view.turns.len(), says(&view, "This Arc is awake")),
        (had, 0)
    );
}

/// Says the last word of move `id` into `world`, as its job does.
async fn moved_on(world: &World, id: &Value) {
    let says = world.call(world.person(), "agents.moved_on", json!({ "move": id }));
    says.await.unwrap();
}

/// The same, of the one move into `world`, under `root`.
async fn through(root: &Path, world: &World) {
    let (store, _) = store_in(root, world.project);
    let id = store.query_row("SELECT id FROM agents_landed", [], |row| {
        row.get::<_, String>(0)
    });
    moved_on(world, &json!(id.unwrap())).await;
}

/// One told of its own Project's Tasks alone, by what it asked or by what it
/// hears, is told in the Project it moves to of what comes there since, and
/// not of what stood there.
#[tokio::test]
async fn an_arc_moved_is_not_told_what_stood_in_the_project_it_comes_to() {
    for by_hears in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let work = World::told_all(root.path()).await;
        let (home, _) = work.beside("Home").await;
        let (arc, _) = work.finish(None, "keep it all in view").await;
        let hears = by_hears.then(|| vec![work.project]);
        arc_alone(&work, &arc, hears.as_ref()).await;
        let tasks = if by_hears { "person" } else { "project" };
        asks(&work, &arc, json!({ "tasks": tasks })).await;
        if !by_hears {
            let less = json!({ "tasks": "person", "off": true });
            asks(&work, &arc, less).await;
        }
        let (stood, _) = home.finish(None, "stood there").await;

        work.move_to(work.person(), &arc, home.project)
            .await
            .unwrap();
        // Nor by another catch-up that comes before its move's own.
        met_again(&home).await;
        let (carried, _) = home.finish(None, "as it was carried").await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        through(root.path(), &home).await;
        home.until(&arc, |v| lines_of(v).contains(&carried)).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let view = home.thread(&arc).await;
        assert!(!lines_of(&view).contains(&stood));
        let both = |line: &String| line.contains("2 of your Person's Tasks");
        assert!(!agent_reads(&view).iter().any(both));
    }
}

/// What an Arc asked to be told of other Tasks goes with it as it moves to
/// another machine, and is what wakes it there (ADR 0220).
#[tokio::test]
async fn an_arc_takes_what_it_asked_for_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (task, _) = on_arc.finish(None, "keep it all in view").await;
    make_arc(&on_arc, &task, None).await;
    asks(&on_arc, &task, json!({ "tasks": "project" })).await;
    let (stands, _) = on_arc.finish(None, "beside it").await;
    on_arc.until(&task, |v| woken_for(v, &stands) == 1).await;
    let ended = |v: &ThreadView| v.turns.iter().all(|t| t.state == TurnState::Done);
    on_arc.until(&task, ended).await;
    let asked = async |world: &World| {
        let waits = world.listed(&task).await.waits;
        let all = waits.iter().map(|on| (on.subject.clone(), on.since > 0));
        json!(all.collect::<Vec<_>>())
    };
    let kept = asked(&on_arc).await;
    assert_eq!(kept, json!([["person", true], ["project", true]]));
    let moved = move_across(&on_arc, &on_mac, &task).await.unwrap();
    // Asked at no time of the other's clock: it catches up here with all
    // that stands at its Person's turn, once.
    let kept = asked(&on_mac).await;
    assert_eq!(kept, json!([["person", false], ["project", false]]));
    moved_on(&on_mac, &moved["move"]).await;
    let said = "As you moved here, 1 of your Person's Tasks stood at";
    let told = |v: &ThreadView| agent_reads(v).iter().any(|line| line.contains(said));
    on_mac.until(&task, told).await;
    // Its own Project is the one it is in now.
    let less = json!({ "tasks": "person", "off": true });
    asks(&on_mac, &task, less).await;
    let (here, _) = on_mac.finish(None, "beside it here").await;
    on_mac.until(&task, |v| woken_for(v, &here) == 1).await;
    let less = json!({ "tasks": "project", "off": true });
    asks(&on_mac, &task, less).await;
    assert_eq!(asked(&on_mac).await, json!([]));
}

#[test]
fn an_arc_catches_up_once_as_its_engine_starts_with_what_each_machine_held() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let restart = |run| both_let_go(run, arc.path(), mac.path());
    // The Mac's Arc hears every Project. A Task of the Mac comes to its
    // turn and wakes it; one of arc's comes to its turn as the road is
    // away, and no wake reaches it.
    let first = runtime();
    let (kept, arc_task, here, there) = first.block_on(async {
        let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
        let (home, _) = on_mac.beside("Home").await;
        let (arc_task, _) = home.finish(None, "keep it all in view").await;
        make_arc(&home, &arc_task, None).await;
        let (here, _) = on_mac.finish(None, "here").await;
        home.until(&arc_task, |v| woken_for(v, &here) == 1).await;
        to_mac.away.store(true, SeqCst);
        let (there, _) = on_arc.finish(None, "there").await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        let told = home.thread(&arc_task).await;
        assert_eq!(woken_for(&told, &there), 0);
        let kept = (home.owner, on_arc.project, home.project);
        (kept, arc_task, here, there)
    });
    restart(first);
    // The Mac starts again while arc is still away: its Arc reads the
    // Mac's own Projects, and waits on arc, told nothing yet.
    let second = runtime();
    second.block_on(async {
        let (_on_arc, home) = again(arc.path(), mac.path(), &kept, true).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(caught_up(&home.thread(&arc_task).await).is_empty());
    });
    restart(second);
    // It starts again with arc there: the Arc is told once of arc's Task,
    // and not again of the Mac's, which woke it already.
    let third = runtime();
    third.block_on(async {
        let (_on_arc, home) = again(arc.path(), mac.path(), &kept, false).await;
        let view = home.until(&arc_task, |v| !caught_up(v).is_empty()).await;
        let told = caught_up(&view);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains("1 of your Person's Tasks"), "{told:?}");
        assert_eq!(woken_for(&view, &here), 1);
        assert_eq!(
            woken_for(&view, &there),
            0,
            "told by the catch-up, not by a wake"
        );
    });
    restart(third);
    // A start with nothing new tells it nothing.
    let fourth = runtime();
    fourth.block_on(async {
        let (_on_arc, home) = again(arc.path(), mac.path(), &kept, false).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_eq!(caught_up(&home.thread(&arc_task).await).len(), 1);
    });
}

/// #5518: the catch-up a start left waiting for a machine ends as the next
/// start's comes, so it says of no Task that comes to its turn after it that
/// it came while Banda was off.
#[test]
fn a_catch_up_an_older_start_left_tells_nothing_after_the_next() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let restart = |run| both_let_go(run, arc.path(), mac.path());
    let first = runtime();
    let (kept, arc_task) = first.block_on(async {
        let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
        let (home, _) = on_mac.beside("Home").await;
        let (arc_task, _) = home.finish(None, "keep it all in view").await;
        make_arc(&home, &arc_task, None).await;
        ((home.owner, on_arc.project, home.project), arc_task)
    });
    restart(first);
    // It reads at 1 s and at 3 s, arc away, and is to read again at 7 s.
    let second = runtime();
    second.block_on(async {
        let (on_arc, _home) = again(arc.path(), mac.path(), &kept, true).await;
        on_arc.finish(None, "while apart").await;
        tokio::time::sleep(Duration::from_millis(3500)).await;
    });
    restart(second);
    let third = runtime();
    third.block_on(async {
        let agents = |name: &str| {
            let root = if name == "arc" { &arc } else { &mac };
            named(name).config_in(tells_all(root.path()))
        };
        let back = again_on(arc.path(), mac.path(), &kept, false, agents);
        let (on_arc, home, to_mac) = back.await;
        home.until(&arc_task, |v| !caught_up(v).is_empty()).await;
        // The wake of this one is lost on the road, so only a catch-up
        // could tell of it.
        to_mac.away.store(true, SeqCst);
        let (now, _) = on_arc.finish(None, "now").await;
        tokio::time::sleep(Duration::from_secs(8)).await;
        let view = home.thread(&arc_task).await;
        assert_eq!(caught_up(&view).len(), 1, "{:?}", agent_reads(&view));
        assert_eq!(woken_for(&view, &now), 0);
    });
}

/// #5302: on machines the owner shares with Ann, each has an Arc on
/// both, woken by their Tasks on either and by no other's; and as one starts
/// again, each Arc is told of its own Person's Task that came to its turn on
/// the other meanwhile. Ann removed from one, her Arc there is told of
/// nothing more, live or as it starts, and her other Arc of what it alone
/// was to hear.
#[test]
fn each_persons_arcs_are_theirs_over_machines_of_more_members() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let restart = |run| both_let_go(run, arc.path(), mac.path());
    let first = runtime();
    let kept = first.block_on(async {
        let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
        (on_arc.owner, on_arc.project, on_mac.project)
    });
    restart(first);
    let (owner, ann) = (kept.0, PersonId::new());
    let role = |machine: &Path, role: Value| {
        roles::write_role(&machine.join(".machine"), owner, ann, role);
    };
    role(arc.path(), json!("member"));
    role(mac.path(), json!("member"));

    let persons = [owner, ann].map(Participant::Person);
    let ended = async |world: &World, who, text: &str| {
        let sent = world.write(who, None, text).await.unwrap();
        world.ended(&sent).await;
        sent["task"].clone()
    };
    let second = runtime();
    let arcs = second.block_on(async {
        let (on_arc, on_mac) = again(arc.path(), mac.path(), &kept, false).await;
        let mut arcs = Vec::new();
        for who in persons {
            let older = ended(&on_arc, who, "older").await;
            let newer = ended(&on_mac, who, "newer").await;
            for (world, task) in [(&on_arc, &older), (&on_mac, &newer)] {
                arc_by(world, who, world.project, task, true).await.unwrap();
            }
            asks(&on_mac, &newer, json!({ "tasks": "person" })).await;
            arcs.push((older, newer));
        }
        for (at, who) in persons.into_iter().enumerate() {
            for world in [&on_arc, &on_mac] {
                let task = ended(world, who, "of theirs").await;
                let ((older, newer), others) = (&arcs[at], &arcs[1 - at]);
                on_arc.until(older, |v| woken_for(v, &task) == 1).await;
                on_mac.until(newer, |v| woken_for(v, &task) == 1).await;
                assert_eq!(woken_for(&on_arc.thread(&others.0).await, &task), 0);
                assert_eq!(woken_for(&on_mac.thread(&others.1).await, &task), 0);
            }
        }
        arcs
    });
    restart(second);

    // One of each comes to its turn on arc, the Mac away.
    let apart = async || {
        let (on_arc, on_mac) = again(arc.path(), mac.path(), &kept, true).await;
        for who in persons {
            ended(&on_arc, who, "while apart").await;
        }
        on_mac
    };
    let told = async |on_mac: &World, newer: &Value| {
        let view = on_mac.thread(newer).await;
        let told = caught_up(&view);
        assert!(
            told.iter()
                .all(|said| said.contains("1 of your Person's Tasks")),
            "{told:?}"
        );
        told.len()
    };
    let third = runtime();
    drop(third.block_on(apart()));
    restart(third);
    let fourth = runtime();
    fourth.block_on(async {
        let (on_arc, on_mac) = again(arc.path(), mac.path(), &kept, false).await;
        for (_, newer) in &arcs {
            on_mac.until(newer, |v| !caught_up(v).is_empty()).await;
            assert_eq!(told(&on_mac, newer).await, 1);
        }

        // Her Arc on the Mac, which hears arc's Project alone now, is told
        // of it until she is a member of the Mac no more, and is of arc still.
        let (her, (older, newer)) = (persons[1], &arcs[1]);
        let names = json!({ "task": newer, "arc": true, "hears": [on_arc.project] });
        arc_asked(&on_mac, her, on_mac.project, names)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        let heard = ended(&on_arc, her, "for both").await;
        on_mac.until(newer, |v| woken_for(v, &heard) == 1).await;
        on_arc.until(older, |v| woken_for(v, &heard) == 1).await;
        let remove = json!({ "person": ann });
        let removed = on_mac.call_in(None, on_mac.person(), "members.remove", remove);
        removed.await.unwrap();
        let passed = ended(&on_arc, her, "for the other alone").await;
        on_arc.until(older, |v| woken_for(v, &passed) == 1).await;
        assert_eq!(woken_for(&on_mac.thread(newer).await, &passed), 0);
    });
    restart(fourth);

    let fifth = runtime();
    drop(fifth.block_on(apart()));
    restart(fifth);
    let sixth = runtime();
    sixth.block_on(async {
        let (_on_arc, on_mac) = again(arc.path(), mac.path(), &kept, false).await;
        let [(_, owners), (_, anns)] = &arcs[..] else {
            panic!("two Persons")
        };
        on_mac.until(owners, |v| caught_up(v).len() == 2).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(told(&on_mac, anns).await, 1, "nothing more");
    });
}
