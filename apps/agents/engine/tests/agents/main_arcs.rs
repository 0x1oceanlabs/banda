use super::*;

/// ADR 0187, #3186: a second main Arc in another Project of the machine,
/// and a third beside the oldest in its own, as a move or an engine from
/// before #3229 left them; at the next start, the oldest alone stays main.
#[test]
fn of_main_arcs_in_projects_of_one_machine_the_oldest_stays_at_a_start() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, work, home, oldest, newer, third) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (home, _) = world.beside("Home").await;
        let (oldest, _) = world.finish(None, "first").await;
        let (newer, _) = home.finish(None, "second").await;
        let (third, _) = world.finish(None, "third").await;
        make_arc(&world, &oldest, None).await;
        world.until(&oldest, |v| v.thread.main).await;
        make_arc(&home, &newer, None).await;
        make_arc(&world, &third, None).await;
        (
            world.owner,
            world.project,
            home.project,
            oldest,
            newer,
            third,
        )
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    // Home's Arc main too, and one beside the oldest, as a move may bring.
    for (project, arcs) in [(home, 1), (work, 2)] {
        let store = root.path().join(".data/projects").join(project.to_string());
        let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
        let made = sql.execute("UPDATE agents_threads SET main = 1 WHERE kind = 'arc'", []);
        assert_eq!(made.unwrap(), arcs);
    }
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = |project| World {
            kernel: kernel.clone(),
            owner,
            project,
            harness: "fake".into(),
        };
        let (world, home) = (world(work), world(home));
        assert!(main_arc(&home, &newer).await);
        home.until_within(Duration::from_secs(30), &newer, |v| !v.thread.main)
            .await;
        world
            .until_within(Duration::from_secs(30), &third, |v| !v.thread.main)
            .await;
        assert!(main_arc(&world, &oldest).await);
    });
}

/// ADR 0187, #3186: where two elections made two main Arcs, at once or
/// apart while a machine was away, the next read that sees both keeps the
/// lower ID, and the other machine turns its own back.
#[test]
fn of_two_main_arcs_the_lower_id_stays_and_the_other_machine_turns_its_back() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = tokio::runtime::Runtime::new().unwrap();
    let (kept, oldest, newer) = first.block_on(async {
        let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
        to_mac.away.store(true, SeqCst);
        let (oldest, _) = on_mac.finish(None, "oldest").await;
        let (newer, _) = on_arc.finish(None, "newer").await;
        make_arc(&on_mac, &oldest, None).await;
        make_arc(&on_arc, &newer, None).await;
        (
            (on_mac.owner, on_arc.project, on_mac.project),
            oldest,
            newer,
        )
    });
    both_let_go(first, arc.path(), mac.path());
    // As two elections at once leave them: each machine's Arc is main.
    for (root, project) in [(arc.path(), kept.1), (mac.path(), kept.2)] {
        let store = root.join(".data/projects").join(project.to_string());
        let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
        sql.execute("UPDATE agents_threads SET main = 1 WHERE kind = 'arc'", [])
            .unwrap();
    }
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let (on_arc, on_mac) = again(arc.path(), mac.path(), &kept, false).await;
        on_arc
            .until_within(Duration::from_secs(30), &newer, |v| !v.thread.main)
            .await;
        assert_eq!(on_arc.thread(&newer).await.thread.kind, TaskKind::Arc);
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(main_arc(&on_mac, &oldest).await);
    });
}

/// #3206: a machine that does not answer is the usual day, as a laptop
/// closed: an Arc made with the other machine away is main at once, not
/// after an hour.
#[tokio::test]
async fn with_the_other_machine_away_an_arc_made_is_main_at_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, _on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    to_mac.away.store(true, SeqCst);
    let (task, _) = on_arc.finish(None, "mine").await;
    make_arc(&on_arc, &task, None).await;
    on_arc
        .until_within(Duration::from_secs(30), &task, |v| v.thread.main)
        .await;
}

/// #3206: two machines apart each elect their own main Arc, and the newer
/// main's Agent makes an Arc. Met again, the lower ID stays; the newer
/// main is turned back, and the Arc it made stays an Arc under the one
/// that remains, as an Arc is under its Person's main, not under the one
/// that made it.
#[tokio::test]
async fn an_arc_made_under_a_main_that_loses_stays_under_the_one_that_remains() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    // arc does not reach the Mac: the Mac's oldest Arc wins whatever it reads.
    to_mac.away.store(true, SeqCst);
    let within = Duration::from_secs(30);

    let (oldest, _) = on_mac.finish(None, "oldest").await;
    let (newer, _) = on_arc.finish(None, "newer").await;
    let (made, _) = on_arc.finish(None, "made by the newer main").await;
    make_arc(&on_mac, &oldest, None).await;
    on_mac
        .until_within(within, &oldest, |v| v.thread.main)
        .await;
    make_arc(&on_arc, &newer, None).await;
    on_arc.until_within(within, &newer, |v| v.thread.main).await;
    let by_newer = Participant::Agent(on_arc.listed(&newer).await.agent);
    arc_by(&on_arc, by_newer, on_arc.project, &made, true)
        .await
        .unwrap();

    // Met again, an election on arc reads the Mac's lower main: as the
    // Person makes another Arc there.
    to_mac.away.store(false, SeqCst);
    let (another, _) = on_arc.finish(None, "another").await;
    make_arc(&on_arc, &another, None).await;
    on_arc
        .until_within(within, &newer, |v| !v.thread.main)
        .await;
    for task in [&newer, &made, &another] {
        let arc = on_arc.thread(task).await.thread;
        assert_eq!((arc.kind, arc.main), (TaskKind::Arc, false), "{task}");
    }
    assert!(main_arc(&on_mac, &oldest).await);
}

/// #5511: an Arc that is main for a while, as its machine is alone, hears
/// every Project meanwhile. What its Agent asked for, and the Projects its
/// Person named for it, are its own again once another is main; unless its
/// Person had it hear every one.
#[tokio::test]
async fn an_arc_main_for_a_while_keeps_what_it_asked_for_and_the_projects_named_for_it() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let within = Duration::from_secs(30);
    let (oldest, _) = on_mac.finish(None, "oldest").await;
    make_arc(&on_mac, &oldest, None).await;
    on_mac
        .until_within(within, &oldest, |v| v.thread.main)
        .await;

    let (newer, _) = on_arc.finish(None, "newer").await;
    arc_alone(&on_arc, &newer, Some(&vec![on_arc.project])).await;
    asks(
        &on_arc,
        &newer,
        json!({ "tasks": "person", "to": "say so" }),
    )
    .await;
    let (beside, _) = on_arc.beside("Beside").await;
    let (left_out, _) = beside.finish(None, "of a Project not named").await;
    let named = json!({ "projects": [on_arc.project] });
    let hears = async || json!(on_arc.listed(&newer).await)["hears"].clone();
    assert_eq!(hears().await, named);
    assert_eq!(woken_for(&on_arc.thread(&newer).await, &left_out), 0);

    // Another Arc made has an election read who is main.
    let elects = async |away: bool| {
        to_mac.away.store(away, SeqCst);
        let (another, _) = on_arc.finish(None, "another").await;
        arc_alone(&on_arc, &another, None).await;
        let main = |v: &ThreadView| v.thread.main == away;
        on_arc.until_within(within, &newer, main).await;
    };
    let asked = async || {
        let waits = on_arc.listed(&newer).await.waits.into_iter();
        json!(waits.map(|on| (on.subject, on.since)).collect::<Vec<_>>())
    };
    let before = asked().await;
    elects(true).await;
    assert_eq!(hears().await, json!("every"));
    // It catches up with what it hears from now.
    on_arc
        .until_within(within, &newer, |v| lines_of(v).contains(&left_out))
        .await;
    elects(false).await;
    assert_eq!(hears().await, named);
    assert_eq!(asked().await, before);

    elects(true).await;
    arc_asked(
        &on_arc,
        on_arc.person(),
        on_arc.project,
        json!({ "task": newer, "arc": true }),
    )
    .await
    .unwrap();
    elects(false).await;
    assert_eq!(hears().await, json!("every"));
}

/// "The lower ID is the main" holds whichever machine held its main
/// longer (ADR 0187; central, #3206). arc's main, elected while both
/// answered, meets an older Arc the Mac elected alone: arc reads on, and
/// within its time the Mac's is the main on both. arc's steps down as an
/// Arc like any other, with all it held: its messages, its unread, its
/// Person's pin, and the Arc its Agent made, under the main that remains.
#[tokio::test]
async fn a_main_held_long_steps_down_for_an_older_arc_elected_alone_and_keeps_all_it_held() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac, to_arc) =
        two_machines_with(arc.path(), mac.path(), reads_on).await;
    let within = Duration::from_secs(30);

    // The Mac's Task is the older; arc's is made main first, both answering.
    let (older, _) = on_mac.finish(None, "older").await;
    let (held, _) = on_arc.finish(None, "held long").await;
    let (made, _) = on_arc.finish(None, "made by the held main").await;
    // Told of every Task as its main Arc alone: its Agent asked for none.
    arc_alone(&on_arc, &held, None).await;
    on_arc.until_within(within, &held, |v| v.thread.main).await;
    let by_held = Participant::Agent(on_arc.listed(&held).await.agent);
    arc_by(&on_arc, by_held, on_arc.project, &made, true)
        .await
        .unwrap();
    on_arc.finish(Some(&held), "more for its Person").await;
    let pin = json!({ "thread": held, "pinned": true });
    (on_arc.call(on_arc.person(), "agents.pin", pin).await).unwrap();
    let pinned = on_arc.listed(&held).await.pinned;
    assert!(pinned.is_some());
    // Held long: arc's elections' one more read, a second on, is over.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (before, unread) = (
        on_arc.thread(&held).await,
        on_arc.listed(&held).await.unread,
    );
    assert!(unread > 0, "it has unread to keep");

    // Apart, the Mac elects its older Arc alone.
    to_mac.away.store(true, SeqCst);
    to_arc.away.store(true, SeqCst);
    make_arc(&on_mac, &older, None).await;
    on_mac.until_within(within, &older, |v| v.thread.main).await;
    assert!(main_arc(&on_arc, &held).await, "two mains while apart");

    // Met again, arc reads on and steps down; nothing else elects.
    to_mac.away.store(false, SeqCst);
    to_arc.away.store(false, SeqCst);
    let after = on_arc.until_within(within, &held, |v| !v.thread.main).await;
    assert!(main_arc(&on_mac, &older).await, "the lower ID stays main");
    assert_eq!(after.thread.kind, TaskKind::Arc);
    // Its messages, all of them, and one quiet line: it is told of every
    // Task no more (ADR 0220).
    let (kept, new) = after.items.split_at(before.items.len());
    assert_eq!(kept, before.items);
    assert_eq!(new.len(), 1, "{new:#?}");
    assert!(
        agent_reads(&after)
            .last()
            .unwrap()
            .contains("`wait` with `tasks`")
    );
    let listed = on_arc.listed(&held).await;
    assert_eq!(
        (listed.unread, listed.pinned),
        (unread, pinned),
        "its unread and pin"
    );
    let made = on_arc.thread(&made).await.thread;
    assert_eq!((made.kind, made.main), (TaskKind::Arc, false));
}

/// Makes `task`, of the Project `sql` is of, a main Arc by its row alone.
fn main_by_row(sql: &rusqlite::Connection, task: &Value) {
    let main = "UPDATE agents_threads SET kind = 'arc', main = 1 WHERE id = ?1";
    let main = sql.execute(main, [task.as_str().unwrap()]);
    assert_eq!(main.unwrap(), 1);
}

/// Whether `task` is a main Arc by its row: a view of one [`main_by_row`]
/// is one its facts do not say.
fn is_main(sql: &rusqlite::Connection, task: &Value) -> bool {
    let main = "SELECT main FROM agents_threads WHERE id = ?1";
    let main = sql.query_row(main, [task.as_str().unwrap()], |row| row.get(0));
    main.unwrap()
}

/// Until `task` is no main Arc by its row.
async fn turned_back(sql: &rusqlite::Connection, task: &Value) {
    let started = std::time::Instant::now();
    while is_main(sql, task) {
        let within = started.elapsed() < Duration::from_secs(30);
        assert!(within, "it is turned back");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// An engine that reads main Arcs on every 200 ms, not ten minutes.
fn reads_on(name: &str) -> Agents {
    named(name).reads_on_every(Duration::from_millis(200))
}

/// #5212: a member's main Arc is never turned back by the owner's older
/// main one on another machine, which knows the owner alone.
#[tokio::test]
async fn a_members_main_arc_stays_beside_the_owners_on_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, _) = two_machines_with(arc.path(), mac.path(), reads_on).await;
    let within = Duration::from_secs(30);

    // The Mac's Task is the older. Ann's on arc is hers before its first
    // turn ends, so arc knows it as nobody else's, and is main by its row,
    // as she is no member there who could make it an Arc.
    let (older, _) = on_mac.finish(None, "the owner's").await;
    let sent = on_arc.send(None, "slow please, hers").await;
    let (hers, sql) = (sent["task"].clone(), store_of(arc.path()));
    began_by(&sql, &hers, &Participant::Person(PersonId::new()));
    on_arc.ended(&sent).await;
    main_by_row(&sql, &hers);

    make_arc(&on_mac, &older, None).await;
    on_mac.until_within(within, &older, |v| v.thread.main).await;
    // Arc read on meanwhile, some ten times over.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(is_main(&sql, &hers), "Ann's is main still");
}

/// #5212: of the owner's main Arcs on two machines one stays, also where
/// the one turned back is one Ann wrote in.
#[tokio::test]
async fn the_owners_arc_a_member_wrote_in_is_turned_back_by_their_older_one_elsewhere() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, _) = two_machines_with(arc.path(), mac.path(), reads_on).await;
    let within = Duration::from_secs(30);
    let (older, _) = on_mac.finish(None, "the owner's").await;
    let (shared, _) = on_arc.finish(None, "shared").await;
    let sql = store_of(arc.path());
    on_arc.another_wrote(arc.path(), &shared);

    // Main by its row, as a view read now would be one its facts do not
    // say; alone there, it would stay so.
    make_arc(&on_mac, &older, None).await;
    on_mac.until_within(within, &older, |v| v.thread.main).await;
    main_by_row(&sql, &shared);
    turned_back(&sql, &shared).await;
    assert!(on_mac.thread(&older).await.thread.main);
}

/// #5212: a main Arc that names the owner by their ID on another machine is
/// theirs in the election as soon as the kernel knows that ID, though its
/// Project has not learned it (#5215): their older main one elsewhere turns
/// it back.
#[tokio::test]
async fn the_owners_arc_of_a_moved_project_is_turned_back_before_it_learns_their_id() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, _) = two_machines_with(arc.path(), mac.path(), reads_on).await;
    let within = Duration::from_secs(30);
    let (older, _) = on_mac.finish(None, "the owner's").await;
    // By the other ID before its first turn ends, so arc knows it as nobody
    // else's. The Project reads whom its rows name as it opens and as a Task
    // arrives, so it learns none here.
    let (sql, there) = (store_of(arc.path()), PersonId::new());
    let sent = on_arc.send(None, "slow please, began there").await;
    let moved = sent["task"].clone();
    began_by(&sql, &moved, &Participant::Person(there));
    on_arc.ended(&sent).await;
    make_arc(&on_mac, &older, None).await;
    on_mac.until_within(within, &older, |v| v.thread.main).await;

    // Main by its row.
    main_by_row(&sql, &moved);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        is_main(&sql, &moved),
        "another Person's, for all this machine knows"
    );

    let (_names, said) = tokio::sync::watch::channel(vec![on_arc.owner, there]);
    let _door = banda_kernel::devices::router(on_arc.kernel.clone(), Named(said), "test");
    turned_back(&sql, &moved).await;
    let learned = "SELECT count(*) FROM agents_owner_names";
    let learned: i64 = sql.query_row(learned, [], |row| row.get(0)).unwrap();
    assert_eq!(learned, 0, "before the Project learned the ID");
}

/// #5412: a Person whose main Arc is gone has another elected with no
/// restart, once every machine answers: the oldest left, by its own Project
/// alone. While one is away, which may hold the main one, none is.
#[tokio::test]
async fn a_main_arc_that_is_gone_is_elected_again_once_every_machine_answers() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac, to_arc) =
        two_machines_with(arc.path(), mac.path(), reads_on).await;
    let within = Duration::from_secs(30);
    let (main, _) = on_mac.finish(None, "the main one").await;
    let (older, _) = on_arc.finish(None, "the older left").await;
    let (beside, _) = on_arc.beside("Beside").await;
    let (newer, _) = beside.finish(None, "the newer left").await;
    make_arc(&on_mac, &main, None).await;
    on_mac.until_within(within, &main, |v| v.thread.main).await;
    make_arc(&on_arc, &older, None).await;
    make_arc(&beside, &newer, None).await;
    // Their making's elections, and one more read of each, are over.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!main_arc(&on_arc, &older).await && !main_arc(&beside, &newer).await);

    // Gone by its row, which queues no election, as the Mac is away.
    to_mac.away.store(true, SeqCst);
    to_arc.away.store(true, SeqCst);
    let gone = "UPDATE agents_threads SET kind = 'task', main = 0 WHERE id = ?1";
    let gone = store_of(mac.path()).execute(gone, [main.as_str().unwrap()]);
    assert_eq!(gone.unwrap(), 1);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!main_arc(&on_arc, &older).await && !main_arc(&beside, &newer).await);

    to_mac.away.store(false, SeqCst);
    to_arc.away.store(false, SeqCst);
    on_arc.until_within(within, &older, |v| v.thread.main).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(main_arc(&on_arc, &older).await);
    assert!(!main_arc(&beside, &newer).await, "one alone");
}

/// #5412: Ann, removed from the machine her main Arc is on, has another
/// elected on the one she stays on, with no restart; the owner's main Arc
/// stays as it was.
#[test]
fn a_member_removed_from_the_machine_of_their_main_arc_has_one_elected_where_they_stay() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let kept = first.block_on(async {
        let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
        (on_arc.owner, on_arc.project, on_mac.project)
    });
    both_let_go(first, arc.path(), mac.path());
    let (owner, ann) = (kept.0, PersonId::new());
    for machine in [arc.path(), mac.path()] {
        roles::write_role(&machine.join(".machine"), owner, ann, json!("member"));
    }

    let within = Duration::from_secs(30);
    let second = runtime();
    second.block_on(async {
        let (on_arc, on_mac) = again_with(arc.path(), mac.path(), &kept, false, reads_on).await;
        let mut arcs = Vec::new();
        for who in [owner, ann].map(Participant::Person) {
            // The older, which is elected, is the Mac's.
            let mut theirs = Vec::new();
            for world in [&on_mac, &on_arc] {
                let sent = world.write(who, None, "hello").await.unwrap();
                world.ended(&sent).await;
                let task = sent["task"].clone();
                arc_by(world, who, world.project, &task, true)
                    .await
                    .unwrap();
                let main = &theirs.first().unwrap_or(&task).clone();
                on_mac.until_within(within, main, |v| v.thread.main).await;
                theirs.push(task);
            }
            arcs.push(theirs);
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
        let [owners, anns] = &arcs[..] else {
            panic!("two Persons")
        };
        assert!(!main_arc(&on_arc, &anns[1]).await, "hers is the Mac's");

        let remove = json!({ "person": ann });
        let removed = on_mac.call_in(None, on_mac.person(), "members.remove", remove);
        removed.await.unwrap();
        on_arc
            .until_within(within, &anns[1], |v| v.thread.main)
            .await;
        assert!(main_arc(&on_mac, &owners[0]).await);
        assert!(!main_arc(&on_arc, &owners[1]).await);
    });
}
