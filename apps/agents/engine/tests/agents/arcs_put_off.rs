use super::*;

const PULL: &str = "https://github.com/acme/app/pull/7";

/// An Arc told of every Task, which waits on a pull request and is woken
/// each hour, at rest; and its Agent.
async fn arc_that_waits(world: &World) -> (Value, Participant) {
    let (arc, view) = world.finish(None, "keep it all in view").await;
    let agent = agent_of(&view);
    make_arc(world, &arc, None).await;
    let every = json!({ "every": "1h" });
    world.call(agent, "agents.wait", every).await.unwrap();
    let wait = json!({ "subject": PULL, "thread": arc, "waits": true });
    world.call(world.person(), "pulls.say", wait).await.unwrap();
    (arc, agent)
}

/// The pull request says `says`, and `arc` has the line of it: what an App
/// says is heard a moment after.
async fn pull_says(world: &World, arc: &Value, says: &str) {
    let lines = |v: &ThreadView| texts(v).iter().filter(|line| line.contains(says)).count();
    let had = lines(&world.thread(arc).await);
    let news = json!({ "subject": PULL, "notice": says });
    world.call(world.person(), "pulls.say", news).await.unwrap();
    world.until(arc, |v| lines(v) > had).await;
}

/// How many turns `arc` had, once each ended.
async fn turns(world: &World, arc: &Value) -> usize {
    let ended = |v: &ThreadView| v.turns.iter().all(|t| t.state == TurnState::Done);
    world.until(arc, ended).await.turns.len()
}

/// Some moments in which an Arc that is told of anything would be.
async fn a_while() {
    tokio::time::sleep(Duration::from_millis(1500)).await;
}

/// How often the Agent of `arc` reads `what`.
async fn reads(world: &World, arc: &Value, what: &str) -> usize {
    let lines = agent_reads(&world.thread(arc).await).into_iter();
    lines.filter(|line| line.contains(what)).count()
}

/// How often `view` says its Arc was told, awake, of what waited.
fn awake(view: &ThreadView) -> usize {
    says(view, "This Arc is awake")
}

/// ADR 0227, decision 9: an Arc its Person put off is stopped. News of a
/// Task, of a pull request and its own time open no turn of it, over a
/// restart too, and as it wakes it is told of them all in one, each once: a
/// time missed five times too.
#[test]
fn an_arc_its_person_put_off_is_told_in_one_turn_as_it_wakes() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()).config_in(tells_all(root.path())),
        async |world| {
            let (arc, _) = arc_that_waits(world).await;
            a_while().await;
            let had = turns(world, &arc).await;
            let later = world.later(world.person(), &arc, Some(in_an_hour()));
            later.await.unwrap();
            let (first, _) = world.finish(None, "first").await;
            pull_says(world, &arc, "Update on #7: merged.").await;
            a_while().await;
            assert_eq!(turns(world, &arc).await, had);
            (arc, first, had)
        },
        |_, _, _| {
            let missed = banda_kernel::now_ms() - 5 * 3_600_000;
            let set = "UPDATE agents_waits SET until = ?1 WHERE source = 'agents.time'";
            assert_eq!(store_of(root.path()).execute(set, [missed]).unwrap(), 1);
        },
        async |world, (arc, first, had)| {
            let (second, _) = world.finish(None, "second").await;
            // Longer than a start's catch-up waits for the network.
            tokio::time::sleep(Duration::from_secs(4)).await;
            assert_eq!(turns(world, &arc).await, had);
            assert!(world.later_of(&arc).await.unwrap().woke.is_none());

            let wake = json!({ "task": arc });
            let woken = world.call(world.person(), "agents.wake", wake).await;
            woken.unwrap();
            world.until(&arc, |v| v.turns.len() > had).await;
            a_while().await;
            assert_eq!(turns(world, &arc).await, had + 1);
            let both = "While you were put off, 2 of your Person's Tasks came to their turn";
            assert_eq!(reads(world, &arc, both).await, 1);
            assert_eq!(reads(world, &arc, "Update on #7: merged.").await, 1);
            assert_eq!(reads(world, &arc, "Your time came: ").await, 1);
            let late = "your Person had put you off";
            assert_eq!(reads(world, &arc, late).await, 1);
            let said = texts(&world.thread(&arc).await);
            let late = |line: &&String| line.contains("but this Arc was put off.");
            assert_eq!(said.iter().filter(late).count(), 1, "{said:?}");

            // Awake, it hears at once again, and of neither once more.
            let (third, _) = world.finish(None, "third").await;
            let view = world.until(&arc, |v| woken_for(v, &third) == 1).await;
            assert_eq!(
                (woken_for(&view, &first), woken_for(&view, &second)),
                (0, 0)
            );
        },
    );
}

/// Of no Task that stands, what else waited is told as it wakes, by its time
/// too; and with nothing that waited, no turn opens.
#[tokio::test]
async fn an_arc_wakes_to_what_else_waited_and_to_nothing_with_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    let had = turns(&world, &arc).await;
    let soon = || Some(banda_kernel::now_ms() + 2_000);
    let me = world.person();
    world.later(me, &arc, soon()).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let woke = async |times: usize| {
        for _ in 0..500 {
            if world.events_of(&arc, "thread.woke").await.len() == times {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the Arc did not wake at its time");
    };
    woke(1).await;
    world.until(&arc, |v| v.turns.len() == had + 1).await;
    assert_eq!(reads(&world, &arc, "you are awake again").await, 1);

    assert_eq!(turns(&world, &arc).await, had + 1);
    world.later(me, &arc, soon()).await.unwrap();
    woke(2).await;
    a_while().await;
    assert_eq!(turns(&world, &arc).await, had + 1);
}

/// Another Agent's message goes through and leaves it put off. Its Person's
/// wakes it, as any Task they put off.
#[tokio::test]
async fn a_message_goes_through_to_an_arc_put_off() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let (arc, _) = arc_that_waits(&world).await;
    let (_, view) = world.finish(None, "one it leads").await;
    a_while().await;
    let had = turns(&world, &arc).await;
    let later = world.later(world.person(), &arc, Some(in_an_hour()));
    later.await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;

    let asks = json!({ "task": arc, "text": "which of the two?" });
    let told = world.call(agent_of(&view), "agents.tell", asks).await;
    told.unwrap();
    world.until(&arc, |v| v.turns.len() == had + 1).await;
    assert_eq!(turns(&world, &arc).await, had + 1);
    assert!(world.later_of(&arc).await.unwrap().woke.is_none());

    // Its turn reads what waits: none opens for that after it.
    pull_says(&world, &arc, "Update on #7: closed.").await;
    world.finish(Some(&arc), "how does it stand?").await;
    assert_eq!(world.woke(&arc).await, Some(Wake::Message));
    a_while().await;
    assert_eq!(turns(&world, &arc).await, had + 2);
}

/// What it waits on itself opens its turn as it wakes where that alone would
/// have: past its turns a day, and in a Project not trusted.
#[tokio::test]
async fn an_arcs_own_waits_open_its_turn_as_it_wakes_past_its_bound_and_with_no_trust() {
    let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let bound = "[arc]\nturns-a-day = 1\ntells = \"all\"\n";
    std::fs::write(config.path().join("agents.toml"), bound).unwrap();
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let world = World::new_with(root.path(), agents).await;
    let (arc, _) = arc_that_waits(&world).await;
    let (first, _) = world.finish(None, "its one turn").await;
    world.until(&arc, |v| woken_for(v, &first) == 1).await;
    let mut had = turns(&world, &arc).await;
    let me = world.person();
    for trusted in [true, false] {
        let trust = json!({ "project": world.project, "trusted": trusted });
        let said = world.call_in(None, me, "projects.trust", trust).await;
        said.unwrap();
        world.later(me, &arc, Some(in_an_hour())).await.unwrap();
        pull_says(&world, &arc, "Update on #7: merged.").await;
        assert_eq!(turns(&world, &arc).await, had);
        let wake = json!({ "task": arc });
        world.call(me, "agents.wake", wake).await.unwrap();
        world.until(&arc, |v| v.turns.len() == had + 1).await;
        had = turns(&world, &arc).await;
    }
}

/// Its Person's archive ends their Later and opens no turn, theirs alone too.
#[tokio::test]
async fn an_arc_put_off_and_archived_is_told_nothing() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    let had = turns(&world, &arc).await;
    for mine in [true, false] {
        world.later(me, &arc, Some(in_an_hour())).await.unwrap();
        pull_says(&world, &arc, "Update on #7: merged.").await;
        let mut ask = json!({ "task": arc });
        if mine {
            ask["mine"] = json!(true);
        }
        world.call(me, "agents.archive", ask).await.unwrap();
        a_while().await;
        assert_eq!(
            turns(&world, &arc).await,
            had,
            "for themselves alone: {mine}"
        );
    }
}

/// Put off by its own Agent, it wakes at the news it waits for; put off
/// until its turn is done, it is stopped by nothing.
#[tokio::test]
async fn an_arc_its_agent_put_off_or_till_its_turn_ends_is_not_stopped() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let (arc, agent) = arc_that_waits(&world).await;
    a_while().await;
    world.later(agent, &arc, Some(in_an_hour())).await.unwrap();
    let (first, _) = world.finish(None, "first").await;
    world.until(&arc, |v| woken_for(v, &first) == 1).await;
    turns(&world, &arc).await;

    let sent = world.waiting(Some(&arc)).await;
    world.later(world.person(), &arc, None).await.unwrap();
    world.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    world.ended(&sent).await;
    let (second, _) = world.finish(None, "second").await;
    world.until(&arc, |v| woken_for(v, &second) == 1).await;
}

/// News that waits is told once, also where its Person archived it meanwhile
/// and put it off anew.
#[tokio::test]
async fn what_waits_for_an_arc_outlives_another_later() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, agent) = arc_that_waits(&world).await;
    a_while().await;
    let had = turns(&world, &arc).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let of = json!({ "task": arc });
    world.call(me, "agents.archive", of.clone()).await.unwrap();
    a_while().await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    a_while().await;
    assert_eq!(turns(&world, &arc).await, had);
    // Its own Agent ends no stop its Person set.
    let by_itself = world.later(agent, &arc, Some(in_an_hour())).await;
    assert!(by_itself.unwrap_err().message.contains("only they change"));
    world.call(me, "agents.wake", of).await.unwrap();
    world.until(&arc, |v| v.turns.len() == had + 1).await;
    assert_eq!(reads(&world, &arc, "you are awake again").await, 1);
}

/// Turned back into a Task, which no Later stops, it reads what waited.
#[tokio::test]
async fn an_arc_put_off_and_turned_back_reads_what_waited() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    let had = turns(&world, &arc).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let back = json!({ "task": arc, "arc": false });
    world.call(me, "agents.make_arc", back).await.unwrap();
    world.until(&arc, |v| v.turns.len() == had + 1).await;
    assert_eq!(reads(&world, &arc, "you are no Arc now").await, 1);
    assert_eq!(turns(&world, &arc).await, had + 1);
}

/// What waited is read with its Person's word into a turn that runs too, and
/// an answer or a command, which takes no line, leaves it to be told.
#[tokio::test]
async fn what_waits_for_an_arc_is_read_whatever_its_person_says() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    world.waiting(Some(&arc)).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    world.steer(&arc, "and this").await;
    assert_eq!(world.woke(&arc).await, Some(Wake::Message));
    let read = |v: &ThreadView| {
        let said = texts(v).into_iter();
        said.filter(|line| line.contains("Steered: ") && line.contains("#7: merged"))
            .count()
            == 1
    };
    world.until(&arc, read).await;
    turns(&world, &arc).await;

    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: closed.").await;
    world.send(Some(&arc), "/review").await;
    let told = |v: &ThreadView| {
        let lines = agent_reads(v).into_iter();
        lines
            .filter(|line| line.contains("you are awake again"))
            .count()
            >= 1
    };
    world.until(&arc, told).await;
}

/// A message that was to take what waited, taken back before its turn, leaves
/// it to be told.
#[tokio::test]
async fn what_waits_for_an_arc_is_told_though_a_message_is_taken_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    world.waiting(Some(&arc)).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let sent = world.send(Some(&arc), "and this").await;
    a_while().await;
    assert_eq!(awake(&world.thread(&arc).await), 0);
    let taken = world.on_turn("agents.withdraw", &sent["turn"]);
    taken.await.unwrap();
    world.until(&arc, |v| awake(v) == 1).await;
}

/// A wait that lasted its time with no news ends while the Arc is put off, as
/// any: nothing goes on to be watched for it. Its Agent reads so as it wakes.
#[tokio::test]
async fn a_wait_of_an_arc_put_off_ends_at_its_time() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    let other = "https://github.com/acme/app/pull/8";
    let wait = json!({
        "subject": other, "thread": arc, "waits": true, "label": "#8", "lasts": 1500,
    });
    world.call(me, "pulls.say", wait).await.unwrap();
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    let had = turns(&world, &arc).await;
    let ended = async || world.events_of(&arc, "wait.ended").await.len();
    for _ in 0..500 {
        if ended().await == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(ended().await, 1);
    a_while().await;
    assert_eq!(turns(&world, &arc).await, had);
    let of = json!({ "task": arc });
    world.call(me, "agents.wake", of).await.unwrap();
    world.until(&arc, |v| v.turns.len() == had + 1).await;
    turns(&world, &arc).await;
    assert_eq!(reads(&world, &arc, "No news of #8").await, 1);
}

/// With another machine away, it is told at once what waited here, and of
/// what stands there once.
#[tokio::test]
async fn an_arc_wakes_at_once_with_a_machine_away() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_on_arc, on_mac, _, to_arc) = both_ways(arc.path(), mac.path()).await;
    let (task, _) = arc_that_waits(&on_mac).await;
    a_while().await;
    let had = turns(&on_mac, &task).await;
    let me = on_mac.person();
    on_mac.later(me, &task, Some(in_an_hour())).await.unwrap();
    pull_says(&on_mac, &task, "Update on #7: merged.").await;
    to_arc.away.store(true, SeqCst);
    let of = json!({ "task": task });
    on_mac.call(me, "agents.wake", of).await.unwrap();
    let told = on_mac.until(&task, |v| v.turns.len() > had);
    let soon = tokio::time::timeout(Duration::from_secs(5), told).await;
    assert!(soon.is_ok(), "it waited for the machine that is away");
    // The tries that go on tell nothing again.
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(turns(&on_mac, &task).await, had + 1);
}

/// Woken by hand behind a message that waits, it is told as that is taken
/// back; and one taken back later on tells nothing again.
#[tokio::test]
async fn an_arc_woken_behind_a_message_is_told_once_as_that_goes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    world.waiting(Some(&arc)).await;
    let sent = world.send(Some(&arc), "and this").await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let of = json!({ "task": arc });
    world.call(me, "agents.wake", of).await.unwrap();
    a_while().await;
    assert_eq!(awake(&world.thread(&arc).await), 0);
    let taken = world.on_turn("agents.withdraw", &sent["turn"]);
    taken.await.unwrap();
    world.until(&arc, |v| awake(v) == 1).await;
    let other = world.send(Some(&arc), "or this").await;
    let taken = world.on_turn("agents.withdraw", &other["turn"]);
    taken.await.unwrap();
    a_while().await;
    assert_eq!(awake(&world.thread(&arc).await), 1);
}

/// Turned back in the Archive, it stays there: what waited opens no turn.
#[tokio::test]
async fn an_arc_turned_back_in_the_archive_stays_there() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    let had = turns(&world, &arc).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let of = json!({ "task": arc });
    world.call(me, "agents.archive", of).await.unwrap();
    let back = json!({ "task": arc, "arc": false });
    world.call(me, "agents.make_arc", back).await.unwrap();
    a_while().await;
    assert_eq!(turns(&world, &arc).await, had);
}

/// A message stopped before it ran took nothing that waited: it is told.
#[tokio::test]
async fn what_waits_for_an_arc_is_told_though_a_message_is_stopped() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    world.waiting(Some(&arc)).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let sent = world.send(Some(&arc), "and this").await;
    a_while().await;
    assert_eq!(awake(&world.thread(&arc).await), 0);
    world.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    world.until(&arc, |v| awake(v) == 1).await;
}

/// Undo of an archive brings it back and puts it off again, a command each:
/// nothing opens between them, and it is told once as it wakes.
#[tokio::test]
async fn an_archive_undone_starts_no_arc_put_off() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    let had = turns(&world, &arc).await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let of = json!({ "task": arc });
    world.call(me, "agents.archive", of.clone()).await.unwrap();
    a_while().await;
    let back = world.call(me, "agents.unarchive", of.clone());
    back.await.unwrap();
    a_while().await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    a_while().await;
    assert_eq!(turns(&world, &arc).await, had);
    world.call(me, "agents.wake", of).await.unwrap();
    world.until(&arc, |v| awake(v) == 1).await;
}

/// #5817: an Arc put off for long reads the last ten lines of each pull
/// request as it wakes, over a restart too, and once how many came before.
/// Its Person reads them all.
#[test]
fn an_arc_put_off_for_long_reads_the_last_lines_of_each_pull_request() {
    let root = tempfile::tempdir().unwrap();
    let other = "https://github.com/acme/app/pull/8";
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()).config_in(tells_all(root.path())),
        async |world| {
            let (arc, _) = arc_that_waits(world).await;
            let wait = json!({ "subject": other, "thread": arc, "waits": true });
            world.call(world.person(), "pulls.say", wait).await.unwrap();
            a_while().await;
            let had = turns(world, &arc).await;
            let later = world.later(world.person(), &arc, Some(in_an_hour()));
            later.await.unwrap();
            for at in 1..=7 {
                pull_says(world, &arc, &format!("Update on #7: check {at:02}.")).await;
            }
            let news = json!({ "subject": other, "notice": "Update on #8: merged." });
            world.call(world.person(), "pulls.say", news).await.unwrap();
            (arc, had)
        },
        |_, _, _| {},
        async |world, (arc, had)| {
            for at in 8..=12 {
                pull_says(world, &arc, &format!("Update on #7: check {at:02}.")).await;
            }
            world.until(&arc, |v| says(v, "Update on #7") == 12).await;
            let wake = json!({ "task": arc });
            let woken = world.call(world.person(), "agents.wake", wake).await;
            woken.unwrap();
            world.until(&arc, |v| v.turns.len() > had).await;
            a_while().await;
            assert_eq!(turns(world, &arc).await, had + 1);
            // The fake agent says what it was sent.
            let view = world.thread(&arc).await;
            let sent = last_reply(&view);
            let of = |what: &str| sent.matches(what).count();
            assert_eq!((of("Update on #7"), of("Update on #8")), (10, 1), "{sent}");
            assert_eq!((of("check 02."), of("check 12.")), (0, 1), "{sent}");
            let left = "check 03. 2 earlier updates on the same are in this chat, and not here.";
            assert_eq!((of(left), of("earlier update")), (1, 1), "{sent}");
        },
    );
}

/// Turned back while a message waits that was to take what came, and that
/// message then taken back: the Task is told all the same.
#[tokio::test]
async fn an_arc_turned_back_behind_a_message_taken_back_reads_what_waited() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    world.waiting(Some(&arc)).await;
    let sent = world.send(Some(&arc), "and this").await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let back = json!({ "task": arc, "arc": false });
    world.call(me, "agents.make_arc", back).await.unwrap();
    a_while().await;
    assert_eq!(reads(&world, &arc, "you are no Arc now").await, 0);
    let taken = world.on_turn("agents.withdraw", &sent["turn"]);
    taken.await.unwrap();
    let told = |v: &ThreadView| says(v, "This Task is stopped no more") == 1;
    world.until(&arc, told).await;
}

/// Sent now into the turn that runs, a message that waited takes along what
/// came: no turn opens for that.
#[tokio::test]
async fn a_message_sent_now_takes_what_waited_for_an_arc_turned_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::told_all(root.path()).await;
    let me = world.person();
    let (arc, _) = arc_that_waits(&world).await;
    a_while().await;
    world.waiting(Some(&arc)).await;
    let sent = world.send(Some(&arc), "and this").await;
    world.later(me, &arc, Some(in_an_hour())).await.unwrap();
    pull_says(&world, &arc, "Update on #7: merged.").await;
    let back = json!({ "task": arc, "arc": false });
    world.call(me, "agents.make_arc", back).await.unwrap();
    let now = world.on_turn("agents.steer", &sent["turn"]);
    now.await.unwrap();
    let read = |v: &ThreadView| {
        let mut said = texts(v).into_iter();
        said.any(|line| line.contains("Steered: ") && line.contains("#7: merged"))
    };
    world.until(&arc, read).await;
    a_while().await;
    assert_eq!(reads(&world, &arc, "you are no Arc now").await, 0);
}
