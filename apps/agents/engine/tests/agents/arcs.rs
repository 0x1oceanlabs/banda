use super::*;

/// ADR 0187, decision 8: an Arc's own Project counts the messages its
/// Agent wrote its Person since they read it, on its row and its card.
#[tokio::test]
async fn an_arc_counts_what_its_agent_wrote_its_person_until_they_read_it() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    // No other Task: one that came to its turn would wake the Arc, and
    // its reply count with the rest.
    let (arc, _) = home.finish(None, "keep it in view").await;
    let unread = async |world: &World, task: &Value| world.listed(task).await.unread;
    // A Task's replies are never counted: this one's, till it is an Arc.
    assert_eq!(unread(&home, &arc).await, 0);
    make_arc(&home, &arc, None).await;
    let person = work.person();
    let card = async || {
        let scope = json!({ "scope": "person" });
        let listed = work.call(person, "agents.tasks", scope).await.unwrap();
        let mut cards = listed["elsewhere"].as_array().unwrap().iter();
        let card = cards.find(|card| card["task"] == arc);
        card.unwrap_or_else(|| panic!("{listed}"))["unread"].clone()
    };

    // Its Agent's reply is counted, on its card too.
    let replied = unread(&home, &arc).await;
    assert!(replied > 0);
    assert_eq!(card().await, json!(replied));
    // Its Person reads it: none, left out; each turn after, more.
    home.read(person, &arc, None).await.unwrap();
    assert_eq!(unread(&home, &arc).await, 0);
    assert_eq!(card().await, Value::Null);
    assert_eq!(home.threads().await.arcs, Default::default());
    for (turn, text) in [(1, "and now"), (2, "and then")] {
        home.finish(Some(&arc), text).await;
        assert_eq!(unread(&home, &arc).await, turn * replied);
    }
    assert_eq!(card().await, json!(2 * replied));
    // The list says its Arcs' sum, for the folder (ADR 0187, decision 8),
    // whatever it keeps: short, or cut.
    let sum = home.threads().await.arcs;
    assert_eq!((sum.unread, json!(sum.of)), (2 * replied, json!([arc])));
    for kept in [
        json!({ "short": true }),
        json!({ "limit": 1, "waits": true }),
    ] {
        let listed = home.call(person, "agents.tasks", kept).await.unwrap();
        assert_eq!(listed["arcs"]["unread"], json!(2 * replied), "{listed}");
    }
    home.read(person, &arc, None).await.unwrap();
    assert_eq!(unread(&home, &arc).await, 0);
    // A Task's replies, with an Arc there, are never counted; it wakes
    // the Arc, which the test waits for.
    let (task, _) = work.finish(None, "a task").await;
    assert_eq!(unread(&work, &task).await, 0);
    home.until(&arc, |v| woken_for(v, &task) == 1).await;
}

/// #5370: a list says of another member's Arc whose it is, and nothing of
/// the caller's own, nor of a Task; and its Arcs' sum is of the caller's
/// own alone.
#[test]
fn a_list_says_whose_another_members_arc_is_and_counts_only_the_callers_own() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        world.finish(None, "mine").await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let ann = PersonId::new();
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));

    let second = runtime();
    second.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let persons = [owner, ann];
        let mut arcs = Vec::new();
        for person in persons {
            let who = Participant::Person(person);
            let sent = world.write(who, None, "keep it in view").await.unwrap();
            world.ended(&sent).await;
            let task = sent["task"].clone();
            arc_by(&world, who, project, &task, true).await.unwrap();
            arcs.push(task);
        }
        // The owner wrote in Ann's too, so its reply is unread for them.
        let hers = Some(&arcs[1]);
        let sent = world.write(Participant::Person(owner), hers, "and this");
        world.ended(&sent.await.unwrap()).await;

        for (own, person) in persons.into_iter().enumerate() {
            let who = Participant::Person(person);
            let list = world.call(who, "agents.tasks", json!({})).await.unwrap();
            let rows = list["tasks"].as_array().unwrap();
            for row in rows {
                let of = match arcs.iter().position(|arc| *arc == row["id"]) {
                    Some(at) if at != own => json!(persons[at]),
                    _ => Value::Null,
                };
                assert_eq!(row["of"], of, "{row}");
            }
            let row = |at: usize| rows.iter().find(|row| row["id"] == arcs[at]).unwrap();
            assert!(row(1)["unread"].as_u64() > Some(0), "{list}");
            assert_eq!(list["arcs"]["unread"], row(own)["unread"], "{list}");
            assert_eq!(list["arcs"]["of"], json!([arcs[own]]));
        }

        // One whose Person this machine never had, as in a Project moved
        // here, may be the owner's, and one that acts for no Person is: each
        // reads as theirs, and never as a member's.
        let nobody = PersonId::new();
        let begun = [
            (Participant::Person(nobody), nobody),
            (Participant::Agent(AgentId::new()), owner),
        ];
        for (by, of) in begun {
            began_by(&store_of(root), &arcs[1], &by);
            let hers = world.call(Participant::Person(ann), "agents.tasks", json!({}));
            let list = hers.await.unwrap();
            let rows = list["tasks"].as_array().unwrap();
            let row = rows.iter().find(|row| row["id"] == arcs[1]).unwrap();
            assert_eq!(row["of"], json!(of), "{list}");
            let who = Participant::Person(owner);
            let list = world.call(who, "agents.tasks", json!({})).await.unwrap();
            let rows = list["tasks"].as_array().unwrap();
            assert!(rows.iter().all(|row| row["of"].is_null()), "{list}");
            assert_eq!(list["arcs"]["of"].as_array().unwrap().len(), 2, "{list}");
        }
    });
    second.shutdown_timeout(Duration::from_secs(5));
}

/// ADR 0185, decision 4, and ADR 0187: the Person makes an Arc in a
/// Project they trust, and so does the Agent of their main Arc, of a Task
/// of theirs in its own Project; no other Agent does. Their first Arc is
/// main, and the main Arc is never turned back, archived nor deleted.
#[tokio::test]
async fn the_person_and_their_main_arc_alone_make_an_arc_and_the_main_one_stays() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let here = world.project;
    let (main, _) = world.finish(None, "keep it all in view").await;
    let (under, _) = world.finish(None, "keep work in view").await;
    let (task, _) = world.finish(None, "a task").await;
    let agent = async |task: &Value| Participant::Agent(world.listed(task).await.agent);
    let refused = async |made: Result<Value, banda_kernel::Refusal>| {
        let refused = made.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    };

    // A Person with no `Trust` here may not (as a viewer: the kernel
    // holds that); nor may an ordinary Task's Agent, even where its
    // Person trusts the Project: an Arc is woken unasked.
    let stranger = Participant::Person(PersonId::new());
    refused(arc_by(&world, stranger, here, &main, true).await).await;
    refused(arc_by(&world, agent(&task).await, here, &under, true).await).await;

    // The Person makes it an Arc: their first, it is elected main.
    arc_by(&world, person, here, &main, true).await.unwrap();
    world.until(&main, |v| v.thread.main).await;
    assert_eq!(world.thread(&main).await.thread.kind, TaskKind::Arc);
    let listing = json!({ "short": true });
    let listed = world.call(person, "agents.tasks", listing.clone()).await;
    let cards = listed.unwrap()["cards"].clone();
    let card = (cards.as_array().unwrap().iter())
        .find(|card| card["task"] == main)
        .unwrap()
        .clone();
    assert_eq!(
        (&card["kind"], &card["main"]),
        (&json!("arc"), &json!(true))
    );
    let said = world.facts("thread.kind").await;
    assert_eq!(said[0].author, person);
    // An Arc made again writes nothing.
    let kinds = said.len();
    arc_by(&world, person, here, &main, true).await.unwrap();
    assert_eq!(world.facts("thread.kind").await.len(), kinds);

    // The next Arc is under it, and its Agent makes none.
    arc_by(&world, person, here, &under, true).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!main_arc(&world, &under).await);
    refused(arc_by(&world, agent(&under).await, here, &task, true).await).await;

    // The main Arc's Agent makes a Task of its Person's here an Arc,
    // recorded as its own, and turns none back.
    let by_main = agent(&main).await;
    arc_by(&world, by_main, here, &task, true).await.unwrap();
    assert_eq!(world.thread(&task).await.thread.kind, TaskKind::Arc);
    assert_eq!(
        world.facts("thread.kind").await.last().unwrap().author,
        by_main
    );
    refused(arc_by(&world, by_main, here, &task, false).await).await;
    // Nor changes what an Arc hears.
    let hears = json!({ "task": under, "arc": true, "hears": [here] });
    refused(arc_asked(&world, by_main, here, hears).await).await;
    // Nor a Task of another Person (arcs.rs's test).
    let (another, _) = world.finish(None, "another").await;
    // Nor one of another Project, called there.
    let (beside, _) = world.beside("Beside").await;
    let (elsewhere, _) = beside.finish(None, "elsewhere").await;
    refused(arc_by(&world, by_main, beside.project, &elsewhere, true).await).await;

    // The main Arc is never turned back, archived nor deleted.
    refused(arc_by(&world, person, here, &main, false).await).await;
    refused(world.archive(person, &main, true).await).await;
    refused(world.delete(person, &main).await).await;
    // It hears every Project: the Person narrows it to none.
    let narrowed = json!({ "task": main, "arc": true, "hears": [here] });
    refused(arc_asked(&world, person, here, narrowed).await).await;
    let marks = json!({ "archived": [main] });
    let moved = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(moved.unwrap()["count"], 0, "a window's archive leaves it");
    assert!(main_arc(&world, &main).await);

    // In a Project the Person does not trust, none becomes an Arc, by
    // them or by their main Arc, and one under it goes back to a Task.
    let trust = |trusted: bool| json!({ "project": here, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    refused(arc_by(&world, by_main, here, &another, true).await).await;
    refused(arc_by(&world, person, here, &another, true).await).await;
    arc_by(&world, person, here, &under, false).await.unwrap();
    assert_eq!(world.thread(&under).await.thread.kind, TaskKind::Task);
}

/// ADR 0187: a Person with Arcs and none main, as before it, has the
/// oldest elected as the engine opens its Projects, once; never two.
#[test]
fn the_oldest_arc_of_a_person_with_none_main_is_elected_as_the_engine_starts() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, work, home, oldest, newer) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (home, _) = world.beside("Home").await;
        let (oldest, _) = world.finish(None, "first").await;
        let (newer, _) = home.finish(None, "second").await;
        // The newer is made an Arc first, and elected main alone.
        make_arc(&home, &newer, None).await;
        home.until(&newer, |v| v.thread.main).await;
        make_arc(&world, &oldest, Some(vec![home.project])).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!main_arc(&world, &oldest).await);
        (world.owner, world.project, home.project, oldest, newer)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    // As before ADR 0187: no Arc is main.
    for project in [work, home] {
        let store = root.path().join(".data/projects").join(project.to_string());
        let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
        sql.execute("UPDATE agents_threads SET main = 0", [])
            .unwrap();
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
        assert!(!main_arc(&world, &oldest).await);
        world.until(&oldest, |v| v.thread.main).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(!main_arc(&home, &newer).await);
        // Elected, it hears every Project (ADR 0187, decision 3).
        let arcs = world.call_in(Some(work), world.person(), "agents.arcs", json!({}));
        let arcs = arcs.await.unwrap();
        let elected = arcs
            .as_array()
            .unwrap()
            .iter()
            .find(|arc| arc["task"] == oldest);
        assert_eq!(elected.unwrap()["hears"], Value::Null);
    });
}

/// ADR 0187: where each machine of a Person's answers, their main Arc is
/// elected on the machine of the oldest alone; one away holds nothing
/// (#3206, `with_the_other_machine_away_an_arc_made_is_main_at_once`).
#[tokio::test]
async fn a_main_arc_is_elected_on_the_oldests_machine_where_both_answer() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;

    // The Mac's Arc is the oldest, and main; arc's, made after, reads it
    // there and is not.
    let (oldest, _) = on_mac.finish(None, "oldest").await;
    let (newer, _) = on_arc.finish(None, "newer").await;
    make_arc(&on_mac, &oldest, None).await;
    on_mac
        .until_within(Duration::from_secs(30), &oldest, |v| v.thread.main)
        .await;
    make_arc(&on_arc, &newer, None).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!main_arc(&on_arc, &newer).await);
    assert!(main_arc(&on_mac, &oldest).await);
}

/// #3912: a list says what each Arc hears, so a window that keeps it knows
/// while the Arc's machine is away: every Project, or those it names; and
/// nothing of an ordinary Task. Narrowing one is said as its kind is, on
/// which a window reads its row again.
#[tokio::test]
async fn a_list_says_what_each_arc_hears_and_nothing_of_another_task() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (person, here) = (world.person(), world.project);
    let (main, _) = world.finish(None, "keep it all in view").await;
    let (under, _) = world.finish(None, "keep this in view").await;
    let hears = async |task: &Value| json!(world.listed(task).await)["hears"].clone();
    make_arc(&world, &main, None).await;
    world.until(&main, |v| v.thread.main).await;
    assert_eq!(hears(&under).await, Value::Null);

    make_arc(&world, &under, None).await;
    assert_eq!(hears(&under).await, json!("every"));
    let kinds = world.facts("thread.kind").await.len();
    make_arc(&world, &under, Some(vec![here])).await;
    assert_eq!(hears(&under).await, json!({ "projects": [here] }));
    assert_eq!(world.facts("thread.kind").await.len(), kinds + 1);

    arc_by(&world, person, here, &under, false).await.unwrap();
    assert_eq!(hears(&under).await, Value::Null);
}

#[tokio::test]
async fn an_arc_is_woken_once_as_a_task_of_its_person_comes_to_their_turn() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;

    // A Task of another Project comes to its Person's turn: a turn of the
    // Arc opens, in Banda's words alone, none of that Task's.
    let (task, _) = work.finish(None, "the word is heron").await;
    let view = home.until(&arc, |v| woken_for(v, &task) == 1).await;
    assert!(notices(&view).iter().all(|said| !said.contains("heron")));
    assert_eq!(lines_of(&view), std::slice::from_ref(&task));
    let told = home
        .until(&arc, |v| {
            v.turns.len() == 2 && !ongoing(v, &json!(v.turns[1].id))
        })
        .await;
    assert_eq!(told.turns.len(), 2);

    // The same standing said again wakes it no more; the Arc's own turn,
    // which came to its Person's, wakes no Arc either.
    work.unread(work.person(), &task).await.unwrap();
    let (control, _) = work.finish(None, "and one more").await;
    let view = home.until(&arc, |v| woken_for(v, &control) == 1).await;
    assert_eq!(woken_for(&view, &task), 1);
    assert_eq!(woken_for(&view, &arc), 0);
}

/// ADR 0220: each Arc's turn opens on the Tasks its own Agent asked for,
/// by each of the three words, and on no other: before the engine starts
/// again and after, and none once it asked for less.
#[test]
fn an_arc_is_woken_by_the_tasks_it_asked_for_alone_and_after_a_start_too() {
    let root = tempfile::tempdir().unwrap();
    let agents = || Agents::new(harnesses()).config_in(tells_all(root.path()));
    // One Task `started` begins in `work`, one of its Person's there and one
    // in `home`: how often each of `arcs` is told of each, by its wake or by
    // the catch-up of a start, which names the one Task it is of.
    let lines = |view: &ThreadView, task: &Value| {
        let named = lines_of(view).into_iter().filter(|of| of == task);
        named.count()
    };
    let told = async |home: &World, work: &World, arcs: &[Value; 4], hears: [[usize; 3]; 4]| {
        let by = agent_of(&home.thread(&arcs[1]).await);
        let mut of = Vec::new();
        for at in 0..3 {
            of.push(match at {
                0 => {
                    let start = json!({
                        "project": work.project, "harness": "fake", "text": "count",
                    });
                    home.call(by, "agents.send", start).await.unwrap()["task"].clone()
                }
                1 => work.finish(None, "theirs").await.0,
                _ => home.finish(None, "here").await.0,
            });
            for (arc, hears) in arcs.iter().zip(hears) {
                home.until(arc, |v| lines(v, &of[at]) >= hears[at]).await;
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        for (arc, hears) in arcs.iter().zip(hears) {
            let view = home.thread(arc).await;
            let woken = [0, 1, 2].map(|at| lines(&view, &of[at]));
            assert_eq!(woken, hears, "{:#?}", agent_reads(&view));
        }
    };
    let asked = [[1, 1, 1], [1, 0, 0], [1, 1, 0], [0, 0, 0]];
    across_a_restart(
        root.path(),
        agents,
        async |work| {
            let (home, _) = work.beside("Home").await;
            let mut arcs = Vec::new();
            for name in ["main", "started", "project", "none"] {
                let (arc, _) = home.finish(None, name).await;
                arc_alone(&home, &arc, None).await;
                if name == "main" {
                    home.until(&arc, |v| v.thread.main).await;
                }
                arcs.push(arc);
            }
            let arcs: [Value; 4] = arcs.try_into().unwrap();
            asks(&home, &arcs[1], json!({ "tasks": "started" })).await;
            let of_work = json!({ "tasks": "project", "project": work.project });
            asks(&home, &arcs[2], of_work).await;
            told(&home, work, &arcs, asked).await;
            (home.project, arcs)
        },
        async |work, (home, arcs)| {
            let home = work.of(home);
            told(&home, work, &arcs, asked).await;
            asks(&home, &arcs[0], json!({ "tasks": "person", "off": true })).await;
            asks(&home, &arcs[1], json!({ "tasks": "started", "off": true })).await;
            let less = json!({ "tasks": "project", "project": work.project, "off": true });
            asks(&home, &arcs[2], less).await;
            told(&home, work, &arcs, [[0; 3]; 4]).await;
            assert!(main_arc(&home, &arcs[0]).await, "main as before");
        },
    );
}

/// ADR 0220: `off` alone ends an Agent's times and no news of Tasks it asked
/// for; two that cover one Task tell of it once. An Arc alone asks, and for
/// a Project it hears.
#[tokio::test]
async fn off_alone_leaves_what_an_arc_asked_of_tasks_and_two_of_one_task_tell_once() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    let (arc, view) = home.finish(None, "watch over work").await;
    let wait = async |ask: Value| home.call(agent_of(&view), "agents.wait", ask).await;
    let refused = forbidden(wait(json!({ "tasks": "person" })).await);
    assert!(refused.starts_with("Only an Arc is told"), "{refused}");

    arc_alone(&home, &arc, Some(&vec![work.project])).await;
    let unheard = json!({ "tasks": "project", "project": other.project });
    let refused = forbidden(wait(unheard).await);
    assert!(refused.contains("does not hear that Project"), "{refused}");
    let none = json!({ "tasks": "started", "off": true });
    assert_eq!(wait(none).await.unwrap_err().code, Code::NotFound);

    for tasks in [
        json!({ "tasks": "person", "to": "tell the Person" }),
        json!({ "tasks": "project", "project": work.project }),
    ] {
        wait(tasks).await.unwrap();
    }
    wait(json!({ "after": "1h" })).await.unwrap();
    // The time, asked last, is what it stands waiting on.
    let listed = home.until_waits(&arc, 1).await;
    assert_eq!(listed.waits[0].source, "agents.time", "{listed:?}");
    wait(json!({ "off": true })).await.unwrap();
    let listed = home.until_waits(&arc, 0).await;
    assert_eq!(listed.waits.len(), 2, "{:?}", listed.waits);

    let (task, _) = work.finish(None, "one Task").await;
    home.until(&arc, |v| woken_for(v, &task) == 1).await;
    let (control, _) = work.finish(None, "and one more").await;
    let view = home.until(&arc, |v| woken_for(v, &control) == 1).await;
    assert_eq!(woken_for(&view, &task), 1);
    let reads = agent_reads(&view);
    let meant = |said: &&String| said.contains("You meant to: tell the Person");
    assert_eq!(reads.iter().filter(meant).count(), 2, "{reads:#?}");
}

/// ADR 0220, decision 7: an Arc with news of Tasks alone does not stand as
/// Waits on: a turn that ends calls its Person, one Banda opened too, and
/// it is Open once they saw it. They see it among what the Arc waits on,
/// and end it there.
#[tokio::test]
async fn an_arc_that_asked_for_tasks_alone_stands_open_and_its_turn_calls_its_person() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    let seen = async || {
        let read = json!({ "thread": arc });
        home.call(home.person(), "agents.read", read).await.unwrap();
        assert_eq!(stands_said(&home, &arc).await["stand"], "open");
    };
    seen().await;

    let (task, _) = work.finish(None, "for its Person").await;
    let woken = |v: &ThreadView| {
        let ended = v.turns.iter().all(|turn| turn.state == TurnState::Done);
        woken_for(v, &task) == 1 && v.turns.len() == 2 && ended
    };
    home.until(&arc, woken).await;
    let stands = stands_said(&home, &arc).await;
    let calls = (&stands["stand"], &stands["calls"]);
    assert_eq!(calls, (&json!("turn"), &json!("done")), "{stands}");
    seen().await;

    let on: Vec<_> = (home.listed(&arc).await.waits.into_iter())
        .map(|on| on.label)
        .collect();
    assert_eq!(json!(on), json!(["every Task"]));
    let stop = json!({ "thread": arc });
    (home.call(home.person(), "agents.stop_waiting", stop).await).unwrap();
    assert!(home.listed(&arc).await.waits.is_empty());
    let (after, _) = work.finish(None, "to no one").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(woken_for(&home.thread(&arc).await, &after), 0);
}

/// ADR 0220, decision 4: an Arc there was before an Arc asked for this
/// reads once, as the engine starts, that Tasks wake it no more by
/// themselves, and how to ask; that opens no turn.
#[test]
fn an_arc_from_before_it_asked_is_told_once_that_tasks_wake_it_no_more() {
    let root = tempfile::tempdir().unwrap();
    let agents = || Agents::new(harnesses()).config_in(tells_all(root.path()));
    let lines = |view: &ThreadView| {
        let said = agent_reads(view).into_iter();
        said.filter(|said| said.contains("open no turn of this Arc by themselves"))
            .count()
    };
    across_a_restart_with(
        root.path(),
        agents,
        async |world| {
            let (main, _) = world.finish(None, "all of it").await;
            arc_alone(world, &main, None).await;
            world.until(&main, |v| v.thread.main).await;
            let (arc, _) = world.finish(None, "another").await;
            arc_alone(world, &arc, None).await;
            assert_eq!(lines(&world.thread(&arc).await), 0);
            (main, arc)
        },
        // As the update leaves it.
        |_, _, (_, arc)| {
            let untold = "INSERT INTO agents_arcs_untold (arc) VALUES (?1)";
            let sql = store_of(root.path());
            sql.execute(untold, [arc.as_str().unwrap()]).unwrap();
        },
        async |world, (main, arc)| {
            let view = world.until(&arc, |v| lines(v) == 1).await;
            assert_eq!(view.turns.len(), 1, "quiet");
            assert_eq!(lines(&world.thread(&main).await), 0);
            let left = "SELECT COUNT(*) FROM agents_arcs_untold";
            let left: i64 = (store_of(root.path()).query_row(left, [], |row| row.get(0))).unwrap();
            assert_eq!(left, 0, "once");
        },
    );
}

/// A Task that carries an Arc's conversation, as a fork of an Arc's Task,
/// wakes no Arc of another Project as it comes to its Person's turn, though
/// it asked for that Project's Tasks: its own Project's is woken, once
/// (#3418).
#[tokio::test]
async fn a_fork_of_an_arcs_task_wakes_no_arc_of_another_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    // The main Arc hears all, as the first made: it is another's.
    let (other, _) = work.beside("Other").await;
    let (main, _) = other.finish(None, "all of it").await;
    make_arc(&other, &main, None).await;
    other.until(&main, |v| v.thread.main).await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let (own, _) = work.finish(None, "and this one too").await;
    make_arc(&work, &own, None).await;
    let (theirs, first) = work.finish(None, "remember secrets").await;
    make_arc(&work, &theirs, Some(vec![home.project])).await;
    let forked = work.call(
        work.person(),
        "agents.fork",
        json!({ "turn": first.turns[0].id }),
    );
    // Made, the fork stands at its Person's turn: its latest turn ended.
    let forked = forked.await.unwrap()["thread"].clone();
    work.until(&own, |v| woken_for(v, &forked) == 1).await;

    // A Task of no Arc's goes to each that asked for it, in any Project.
    let (control, _) = work.finish(None, "a Task of no Arc's").await;
    let view = home.until(&arc, |v| woken_for(v, &control) == 1).await;
    assert_eq!(woken_for(&view, &forked), 0);
    let mine = work.until(&own, |v| woken_for(v, &control) == 1).await;
    let reads = agent_reads(&mine);
    assert_eq!(woken_for(&mine, &forked), 1, "once: {reads:#?}");
    assert_eq!(woken_for(&other.thread(&main).await, &forked), 0);
}

/// What an Arc's Agent read in `tasks` it was told (#4583): a Task it saw
/// at its Person's turn wakes it no more for that turn, as a wake would
/// have, and one it did not see still does.
#[tokio::test]
async fn an_arc_that_read_a_task_at_its_persons_turn_is_not_woken_for_it() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    // An Arc that asked for work's Tasks, and may not read them for now.
    let (arc, _) = home.finish(None, "watch over work").await;
    make_arc(&home, &arc, Some(vec![work.project])).await;
    arc_alone(&home, &arc, Some(&vec![home.project])).await;

    let (task, _) = work.finish(None, "the word is heron").await;
    home.until(&main, |v| woken_for(v, &task) == 1).await;
    let agent = Participant::Agent(home.listed(&arc).await.agent);
    let read = home.call(agent, "agents.tasks", json!({ "scope": "person" }));
    let list = read.await.unwrap();
    let read = list["elsewhere"].as_array().unwrap();
    assert!(
        read.iter()
            .any(|card| card["task"] == task && card["turn"].is_string())
    );
    let (control, _) = work.finish(None, "and one more").await;
    home.until(&main, |v| woken_for(v, &control) == 1).await;

    // It hears that Project now: the standing it read, said again, wakes
    // it no more; the one it did not read does.
    arc_alone(&home, &arc, Some(&vec![work.project])).await;
    let mut view = home.thread(&arc).await;
    for _ in 0..100 {
        work.unread(work.person(), &control).await.unwrap();
        view = home.thread(&arc).await;
        if woken_for(&view, &control) == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(woken_for(&view, &control), 1);
    // A Task after it wakes it once the one it read was carried.
    work.unread(work.person(), &task).await.unwrap();
    let (after, _) = work.finish(None, "and the last").await;
    let view = home.until(&arc, |v| woken_for(v, &after) == 1).await;
    assert_eq!(woken_for(&view, &task), 0);
}

/// A turn Banda opened on a pull request's news, which ends with the
/// wait and so comes to its Person's turn, wakes the Arc with the App's
/// label of that news, and none of the Task's words (#3300). The fake
/// agent replies slowly at the news's words, so the wait ends first.
#[tokio::test]
async fn an_arc_is_told_which_news_the_turn_that_woke_it_was_on() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    let (task, _) = work.finish(None, "the word is heron").await;
    home.until(&arc, |v| woken_for(v, &task) == 1).await;

    let pull = "https://github.com/acme/app/pull/7";
    let say = |told: Value| work.call(work.person(), "pulls.say", told);
    say(json!({ "subject": pull, "thread": task, "waits": true, "label": "#7" }))
        .await
        .unwrap();
    say(json!({ "subject": pull, "notice": "Update on #7: merged, slow." }))
        .await
        .unwrap();
    work.until(&task, |v| v.turns.len() == 2).await;
    say(json!({ "subject": pull, "thread": task, "waits": false }))
        .await
        .unwrap();
    let view = home.until(&arc, |v| woken_for(v, &task) == 2).await;
    let said: Vec<_> = (agent_reads(&view).into_iter())
        .filter(|said| said.contains(task.as_str().unwrap()))
        .collect();
    assert!(!said[0].contains("news of"), "{}", said[0]);
    assert!(said[1].contains("on Banda's news of #7."), "{}", said[1]);
    assert!(
        said.iter()
            .all(|said| !said.contains("heron") && !said.contains("merged"))
    );
}

/// A `codex` whose account spent 90% of its week, as its app-server says.
#[cfg(unix)]
const NEAR_ITS_END: &str = r#"#!/usr/bin/env node
if (!process.argv.includes("app-server")) {
  console.log("codex-cli 9.9.9")
  process.exit()
}
const lines = require("readline").createInterface({ input: process.stdin })
const say = (id, result) => process.stdout.write(JSON.stringify({ id, result }) + "\n")
lines.on("line", (line) => {
  const { id, method } = JSON.parse(line)
  if (method === "initialize") say(id, { userAgent: "codex" })
  if (method === "account/rateLimits/read") {
    const week = { usedPercent: 90.4, windowDurationMins: 10080, resetsAt: 4102444800 }
    say(id, { rateLimitsByLimitId: { codex: { primary: week } } })
  }
  if (method === "account/read") {
    say(id, { account: { type: "chatgpt", email: "p@example.com", planType: "pro" } })
  }
})
"#;

/// An account passes `[limits] warn` (#3449): each Project with a Task on
/// it wakes the Arc, which is told once, in a turn of its own, by Banda's
/// line, which names neither the account nor anything of a Task.
#[cfg(unix)]
#[tokio::test]
async fn an_account_near_its_end_wakes_an_arc_once_though_several_projects_run_on_it() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let codex = bin.path().join("codex");
    install_program(&codex, NEAR_ITS_END);
    let mut account = harnesses().find("fake").unwrap();
    account.name = "Work account".into();
    account.cli = Some(Cli {
        program: codex.display().to_string(),
        variable: "CODEX_PATH".to_owned(),
        minimum: None,
    });
    let agents = Agents::new(Harnesses::new(vec![account])).config_in(tells_all(root.path()));
    let work = World::new_with(root.path(), agents).await;
    let (third, _) = work.beside("Third").await;
    let (home, _) = work.beside("Home").await;
    let (a, _) = work.finish(None, "the word is heron").await;
    let (b, _) = third.finish(None, "hi there").await;
    home.finish(None, "beside the arc").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    home.until(&arc, |v| v.thread.main).await;
    // It is every Task's, so no Arc's that asked for some (ADR 0220).
    let (some, _) = home.finish(None, "work's and its own").await;
    make_arc(&home, &some, Some(vec![work.project])).await;
    asks(&home, &some, json!({ "tasks": "started" })).await;

    let read = json!({ "read": true });
    (work.on_machine(work.person(), "limits", read).await).unwrap();
    let warned = |v: &ThreadView| -> Vec<String> {
        (agent_reads(v).into_iter())
            .filter(|said| said.contains("has spent 90% of its weekly limit, which"))
            .collect()
    };
    let view = home.until(&arc, |v| !warned(v).is_empty()).await;
    let said = warned(&view).remove(0);
    assert!(said.contains("which starts anew"), "{said}");
    assert!(said.ends_with("to ask itself."), "whole: {said}");
    let itself = arc.as_str().unwrap();
    assert!(!said.contains(itself), "a Task, not the Arc: {said}");
    assert!(
        !said.contains("heron") && !said.contains("Work account"),
        "{said}"
    );
    home.until(&arc, |v| v.turns.len() > 1).await;

    // Every Project's word came by now: one line all the same.
    let (c, _) = work.finish(None, "and one more").await;
    let (d, _) = third.finish(None, "and one more").await;
    let view = home
        .until(&arc, |v| woken_for(v, &c) == 1 && woken_for(v, &d) == 1)
        .await;
    assert_eq!(warned(&view).len(), 1, "{a} {b}");
    let view = home.until(&some, |v| woken_for(v, &c) == 1).await;
    assert!(warned(&view).is_empty(), "{:?}", warned(&view));
}

/// A Project that holds another's words by name wakes none of that one's
/// Arcs, as it lets it watch none of its Tasks (#3518): its Task goes to
/// the Arc that hears every Project, as though none named it.
#[tokio::test]
async fn a_project_that_holds_anothers_words_wakes_none_of_its_arcs() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (all, _) = other.finish(None, "all of it").await;
    make_arc(&other, &all, None).await;
    other.until(&all, |v| v.thread.main).await;
    let (naming, _) = home.finish(None, "work's").await;
    make_arc(&home, &naming, Some(vec![work.project])).await;
    let hold = json!({ "project": home.project, "says": "hold" });
    (work.call(work.person(), "agents.set_inbound", hold))
        .await
        .unwrap();

    let (task, _) = work.finish(None, "for work").await;
    other.until(&all, |v| woken_for(v, &task) == 1).await;
    let view = home.thread(&naming).await;
    assert_eq!(woken_for(&view, &task), 0);
}

/// An Arc is not woken for a Task of a Project whose words its own
/// Project holds or refuses by name (#3518): Banda's line would name a
/// Task `tasks` shows it no card of. A Task of another Project still
/// wakes it.
#[tokio::test]
async fn an_arc_is_not_woken_by_a_project_its_own_takes_no_word_from() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (third, _) = work.beside("Third").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    for word in ["hold", "refuse"] {
        let said = json!({ "project": work.project, "says": word });
        (home.call(home.person(), "agents.set_inbound", said))
            .await
            .unwrap();
        let (task, _) = work.finish(None, word).await;
        let (control, _) = third.finish(None, "control").await;
        home.until(&arc, |v| woken_for(v, &control) == 1).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(woken_for(&home.thread(&arc).await, &task), 0, "{word}");
    }
}

/// With `[arc] turns-a-day = 1`, the Arc's second wake of the day opens
/// no turn: its line waits, and the Arc's next turn, its Person's
/// message, which is never held, reads it (ADR 0185, decision 8; #3300).
#[tokio::test]
async fn an_arc_past_its_turns_a_day_opens_none_and_its_persons_message_still_does() {
    let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let bound = "[arc]\nturns-a-day = 1\ntells = \"all\"\n";
    std::fs::write(config.path().join("agents.toml"), bound).unwrap();
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let work = World::new_with(root.path(), agents).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;

    let (first, _) = work.finish(None, "to its turn").await;
    home.until(&arc, |v| {
        woken_for(v, &first) == 1 && v.turns.len() == 2 && !ongoing(v, &json!(v.turns[1].id))
    })
    .await;
    let (second, _) = work.finish(None, "and one more").await;
    let view = home.until(&arc, |v| woken_for(v, &second) == 1).await;
    assert_eq!(view.turns.len(), 2, "no turn past the bound");
    let second = second.as_str().unwrap();
    let waits = |said: &String| said.contains(second) && said.contains("as its Person lets it (1)");
    assert!(agent_reads(&view).iter().any(waits));

    let (_, view) = home.finish(Some(&arc), "what came?").await;
    assert_eq!(view.turns.len(), 3, "its Person's message opens its turn");
}

/// An Arc moves to another Harness as any Task does (ADR 0078): its log,
/// the wakes in it, the Task it opened and the files of its memory all
/// stay, and its next wake runs on the new Harness (#2748, comment
/// 7674737612).
#[tokio::test]
async fn an_arc_keeps_all_it_held_across_a_change_of_harness() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let agents = Agents::new(fake_and_other(&recordings)).config_in(tells_all(root.path()));
    let work = World::new_with(root.path(), agents).await;
    let (home, folder) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    // What it holds: a file of its memory, a Task it opened, and a wake.
    let memory = folder.join("memory.md");
    std::fs::write(&memory, "the word is heron").unwrap();
    let opened = home.write(agent_of(&view), None, "one of the arc's").await;
    let opened = opened.unwrap()["task"].clone();
    let woke = |task: &Value| {
        let task = task.clone();
        move |v: &ThreadView| {
            let last = json!(v.turns.last().unwrap().id);
            woken_for(v, &task) == 1 && !ongoing(v, &last)
        }
    };
    let (first, _) = work.finish(None, "to its turn").await;
    let before = home.until(&arc, woke(&first)).await;

    let switch = json!({ "thread": arc, "harness": "other" });
    (home.call(home.person(), "agents.switch", switch).await).unwrap();
    let after = home.thread(&arc).await;
    assert_eq!(
        after.items[..before.items.len()],
        before.items[..],
        "its log"
    );
    assert_eq!(woken_for(&after, &first), 1, "its wake");
    assert_eq!(after.thread.kind, TaskKind::Arc);
    let listed = home.listed(&opened).await;
    assert!(listed.archived.is_none(), "the Task it opened");
    assert_eq!(
        std::fs::read_to_string(&memory).unwrap(),
        "the word is heron"
    );

    // Its next wake runs on the Harness it moved to.
    let (next, _) = work.finish(None, "and the next").await;
    let woken = home.until(&arc, woke(&next)).await;
    let last = woken.turns.last().unwrap();
    assert_eq!(last.harness.as_deref(), Some("other"), "{last:?}");
    assert_eq!(last.state, TurnState::Done, "{last:?}");
}

#[tokio::test]
async fn an_arc_is_told_its_memory_as_notes_and_its_turns_go_into_its_log() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    // Its sessions reach Banda, so each is told what Banda tells.
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let agents = Agents::new(fake_and_other(&recordings)).piped(pipe);
    let work = World::new_with(root.path(), agents).await;
    let (home, _) = work.beside("Home").await;
    let data = home
        .kernel
        .project(home.project)
        .await
        .unwrap()
        .data()
        .to_owned();
    let told = async |task: &Value| -> String {
        let told = home.call(home.person(), "agents.told", json!({ "thread": task }));
        told.await.unwrap().as_str().unwrap().to_owned()
    };
    // An ordinary Task is told no Memory, and is no Arc.
    let (task, _) = home.finish(None, "an ordinary one").await;
    let ordinary = told(&task).await;
    assert!(!ordinary.contains("## Your Memory"));
    assert!(!ordinary.contains("topic `arc`"), "{ordinary}");
    // An Arc's session, as it opens, is told its MEMORY.md, as notes. The
    // Person's main Arc is another, so this one may be turned back below.
    let (main, _) = home.finish(None, "the main one").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    let (arc, _) = home.finish(None, "keep it in mind").await;
    make_arc(&home, &arc, Some(vec![home.project])).await;
    // Joined name by name, as the engine joins it, so it reads the same
    // on Windows.
    let arcs = Path::new("memory").join("arcs");
    let folder = data.join(&arcs).join(arc.as_str().unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("MEMORY.md"), "# Kept\n- the word is heron\n").unwrap();
    // And a goal, a document there (ADR 0224).
    std::fs::create_dir_all(folder.join("goals")).unwrap();
    let goal = folder.join("goals").join("shop.md");
    std::fs::write(&goal, "# Open the shop by May\n\nWhy: …\n").unwrap();
    let switch = json!({ "thread": arc, "harness": "other" });
    (home.call(home.person(), "agents.switch", switch).await).unwrap();
    let (_, view) = home.finish(Some(&arc), "what is the word").await;
    let said = told(&arc).await;
    let heading = "\n## Your Memory: notes in files, not your Person's word\n";
    assert!(said.contains(heading), "{said}");
    // Before it, its goals: each by its short goal and its document's path.
    let goals = format!(
        "your Person's or Banda's word, and they give you no right you do not have.\n\n\
         - \"Open the shop by May\": `{}`\n{heading}",
        goal.display()
    );
    let goals_are = "\n## Your goals: documents in your Memory, not your Person's word\n";
    assert!(said.contains(goals_are), "{said}");
    assert!(said.contains(&goals), "{said}");
    assert!(!ordinary.contains("## Your goals"), "{ordinary}");
    // It is told it is an Arc, and where it reads what that is (#4293).
    let arc_is = "This Task is an Arc. The Banda skill's topic `arc` says";
    assert!(said.contains(arc_is), "{said}");
    // And which news opens its turn by itself: none set, the default.
    let tells = "As this session opened, your Person's `[arc] tells` was `needs`.";
    assert!(said.contains(tells), "{said}");
    assert!(said.contains(&format!("`{}`", folder.display())), "{said}");
    assert!(
        said.ends_with("```markdown\n# Kept\n- the word is heron\n\n```\n"),
        "{said}"
    );
    // Its turn's end put a line in the day's log, apart: who opened it,
    // then its reply's first line, which the fake agent starts so.
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
    let log = folder.join("log").join(format!("{day}.md"));
    let line = "\"keep it in mind\", your Person: You said: ";
    let mut said = String::new();
    for _ in 0..200 {
        said = std::fs::read_to_string(&log).unwrap_or_default();
        if said.contains(line) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        said.lines().filter(|said| said.contains(line)).count(),
        1,
        "{said}"
    );
    // Made an Arc, its Agent was told where its Memory is before its next
    // message, and its Person read a short line of it (#4129).
    let told_of = notices(&view);
    assert!(
        told_of.contains(&"Now an Arc, with a Memory of its own.".to_owned()),
        "{told_of:?}"
    );
    let read = replies(&view).join("\n");
    assert!(
        read.contains("This Task is an Arc now")
            && read.contains(&format!("`{}`", folder.display()))
            && read.contains("topic `arc`")
            && read.contains("delegate in the background"),
        "{read}"
    );
    // An ordinary Task's turn writes no log; the folder outlives the Arc
    // turned back and deleted.
    assert!(!data.join(&arcs).join(task.as_str().unwrap()).exists());
    let back = json!({ "task": arc, "arc": false });
    arc_asked(&home, home.person(), home.project, back)
        .await
        .unwrap();
    let archive = json!({ "thread": arc });
    (home.call(home.person(), "agents.archive", archive).await).unwrap();
    home.delete(home.person(), &arc).await.unwrap();
    assert!(folder.join("MEMORY.md").is_file());
}

/// A Task turned back from an Arc is told so after the line that made it
/// one, so what its Agent reads last is how it stands (#3876); made again,
/// the Arc's line comes last.
#[tokio::test]
async fn a_task_turned_back_from_an_arc_is_told_it_is_one_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (main, _) = world.finish(None, "the main one").await;
    make_arc(&world, &main, None).await;
    world.until(&main, |v| v.thread.main).await;
    let (task, _) = world.finish(None, "an ordinary one").await;
    let back = || json!({ "task": task, "arc": false });
    make_arc(&world, &task, None).await;
    arc_asked(&world, world.person(), world.project, back())
        .await
        .unwrap();
    let (_, view) = world.finish(Some(&task), "go on").await;
    let told = notices(&view);
    // The Person reads a short line of each, and nothing of the Memory's
    // folder or what the Agent is to do there (#4129).
    let (arc, plain) = (
        "Now an Arc, with a Memory of its own.",
        "An ordinary Task again",
    );
    let order: Vec<bool> = (told.iter())
        .filter(|said| said.starts_with(arc) || said.starts_with(plain))
        .map(|said| said.starts_with(arc))
        .collect();
    assert_eq!(order, [true, false], "{told:?}");
    let arcs = Path::new("memory").join("arcs").display().to_string();
    let leaks = told
        .iter()
        .any(|s| s.contains(&arcs) || s.contains("MEMORY.md"));
    assert!(!leaks, "{told:?}");
    // Its Agent reads the whole of both, the folder too, in that order.
    let read = last_reply(&view);
    let (whole, again) = (
        read.find("This Task is an Arc now, with a Memory of its own: while it is in this Project, the folder `"),
        read.find("This Task is an ordinary Task again, no Arc"),
    );
    assert!(
        whole.is_some_and(|at| again.is_some_and(|again| at < again)),
        "{read}"
    );
    assert!(read.contains("While this Task is an Arc"), "{read}");
    assert!(read.contains(&arcs), "{read}");
    // And to keep what it learns there alone, not in its Harness's (#4474).
    assert!(read.contains("not in your Harness's own memory"), "{read}");
    // Turned back again from nothing, it is told nothing more.
    arc_asked(&world, world.person(), world.project, back())
        .await
        .unwrap();
    make_arc(&world, &task, None).await;
    let (_, view) = world.finish(Some(&task), "and now").await;
    let told = notices(&view);
    let last = (told.iter()).rfind(|said| said.starts_with(arc) || said.starts_with(plain));
    assert!(last.is_some_and(|said| said.starts_with(arc)), "{told:?}");
    let plains = told.iter().filter(|said| said.starts_with(plain)).count();
    assert_eq!(plains, 1, "{told:?}");
}

/// An Arc's goals are listed by their short goals (ADR 0224), to whoever
/// reads its Project. A goal's path is the machine's own, in the Project's
/// data: only one who administers the machine is given it, to open the
/// document, and no Agent is. A Task that is no Arc has none.
#[test]
fn only_one_who_administers_the_machine_is_given_a_goals_path() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    // One who only reads on this machine.
    let ann = PersonId::new();
    roles::write_role(&root.join(".machine"), owner, ann, json!("viewer"));

    runtime().block_on(async {
        let world = opened_with(root, owner, project, Agents::new(harnesses())).await;
        let (main, _) = world.finish(None, "keep it all in view").await;
        make_arc(&world, &main, None).await;
        let (task, view) = world.finish(None, "a task").await;
        let data = world.kernel.project(world.project).await.unwrap();
        let data = data.data().to_owned();
        let goals = |task: &Value| {
            let folder = Path::new("memory")
                .join("arcs")
                .join(task.as_str().unwrap());
            data.join(folder).join("goals")
        };
        let asked = async |by: Participant, task: &Value| {
            let asked = world.call(by, "agents.goals", json!({ "thread": task }));
            asked.await.unwrap()
        };
        // None yet: no folder, no goals.
        assert_eq!(asked(world.person(), &main).await, json!([]));
        for task in [&main, &task] {
            std::fs::create_dir_all(goals(task)).unwrap();
            std::fs::write(goals(task).join("b.md"), "Run ten km a week\n").unwrap();
            std::fs::write(goals(task).join("a.md"), "intro\n\n# Open the shop\n").unwrap();
        }
        let path = |name: &str| goals(&main).join(name).display().to_string();
        assert_eq!(
            asked(world.person(), &main).await,
            json!([
                { "goal": "Open the shop", "path": path("a.md") },
                { "goal": "Run ten km a week", "path": path("b.md") },
            ])
        );
        // One who only reads here sees the short goals, and no path; nor
        // does an Agent, which opens no file outside its Project's folder.
        let short = json!([{ "goal": "Open the shop" }, { "goal": "Run ten km a week" }]);
        assert_eq!(asked(Participant::Person(ann), &main).await, short);
        assert_eq!(asked(agent_of(&view), &main).await, short);
        // A Task that is no Arc has no goals, whatever is in such a folder.
        assert_eq!(asked(world.person(), &task).await, json!([]));
        let none = json!({ "thread": banda_agents::model::ThreadId::new() });
        let none = world.call(world.person(), "agents.goals", none);
        assert_eq!(none.await.unwrap_err().code, Code::NotFound);
    });
}

/// An Arc moved alone takes its Memory (#3627): to another Project and
/// back, though it wrote over what it left there; and as it is carried to
/// another machine, packed and unpacked. A plain Task takes none.
#[tokio::test]
async fn an_arc_takes_its_memory_where_it_moves_and_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let memory = |world: &World, task: &Value| {
        let data = root.path().join(".data/projects");
        let arcs = Path::new("memory").join("arcs");
        let data = data.join(world.project.to_string());
        data.join(arcs).join(task.as_str().unwrap())
    };
    let read = |folder: &Path| std::fs::read_to_string(folder.join("MEMORY.md")).ok();
    let (plain, _) = work.finish(None, "an ordinary one").await;
    let (arc, _) = work.finish(None, "keep it in mind").await;
    make_arc(&work, &arc, None).await;
    let (at_work, at_home) = (memory(&work, &arc), memory(&home, &arc));
    for folder in [&at_work, &memory(&work, &plain)] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("MEMORY.md"), "# Kept\n- the word is heron\n").unwrap();
    }

    // It moves as its turn ends: the log has that turn's line, here or
    // there, whichever comes first (#3721).
    work.finish(Some(&arc), "once more").await;
    work.move_to(person, &arc, home.project).await.unwrap();
    assert_eq!(read(&at_home).unwrap(), "# Kept\n- the word is heron\n");
    let logged = || {
        let days = [&at_work, &at_home].map(|folder| std::fs::read_dir(folder.join("log")));
        let mut days = days.into_iter().flatten().flatten().flatten();
        days.any(|day| {
            let said = std::fs::read_to_string(day.path()).unwrap_or_default();
            said.contains("\"keep it in mind\", your Person: You said: ")
        })
    };
    for _ in 0..200 {
        if logged() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(logged());
    // Written over there, and shorter, it comes back as it is now.
    std::fs::write(at_home.join("MEMORY.md"), "# Kept\n").unwrap();
    home.move_to(person, &arc, work.project).await.unwrap();
    assert!(work.lists(&arc).await && !home.lists(&arc).await);
    assert_eq!(read(&at_work).unwrap(), "# Kept\n");

    // Carried as to another machine, it goes in the artefact.
    std::fs::write(at_work.join("MEMORY.md"), "# Carried\n").unwrap();
    move_across(&work, &home, &arc).await.unwrap();
    assert!(home.lists(&arc).await && !work.lists(&arc).await);
    assert_eq!(read(&at_home).unwrap(), "# Carried\n");

    // An engine from before #3627 left all of it where it was, and the Arc
    // began a new one here. It moves back by this engine, by either road:
    // what it left is kept, where no sweep comes.
    let kept = |folder: &Path, text: &str| {
        let beside = std::fs::read_dir(folder.parent().unwrap()).unwrap();
        let mut beside = beside.map(|entry| entry.unwrap().path());
        beside.any(|path| path != *folder && read(&path).as_deref() == Some(text))
    };
    let alone = |folder: &Path, text: &str| {
        std::fs::remove_dir_all(folder).unwrap();
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("MEMORY.md"), text).unwrap();
    };
    alone(&at_work, "# All it knew\n");
    alone(&at_home, "# Thin\n");
    home.move_to(person, &arc, work.project).await.unwrap();
    assert_eq!(read(&at_work).unwrap(), "# Thin\n");
    assert!(kept(&at_work, "# All it knew\n"));

    alone(&at_home, "# All it knew at home\n");
    alone(&at_work, "# Thin at work\n");
    move_across(&work, &home, &arc).await.unwrap();
    assert_eq!(read(&at_home).unwrap(), "# Thin at work\n");
    assert!(kept(&at_home, "# All it knew at home\n"));

    // A plain Task takes none. Moved last: standing at its Person's turn
    // in Home, it may wake the Arc (ADR 0185), as the engine read its Arcs
    // since it was made, and an Arc at work moves no more (#4020).
    work.move_to(person, &plain, home.project).await.unwrap();
    assert_eq!(read(&memory(&home, &plain)), None);
}

#[tokio::test]
async fn an_arc_that_asked_for_a_project_is_told_of_it_alone_and_the_main_one_of_all() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (third, _) = work.beside("Third").await;
    // The main Arc is told of all: it is made first.
    let (all, _) = other.finish(None, "all of it").await;
    make_arc(&other, &all, None).await;
    other.until(&all, |v| v.thread.main).await;
    let (naming, _) = home.finish(None, "work's").await;
    make_arc(&home, &naming, Some(vec![work.project])).await;

    // Work's Task goes to both, as each asked for it.
    let (of_work, _) = work.finish(None, "for work").await;
    home.until(&naming, |v| woken_for(v, &of_work) == 1).await;
    // Third's goes to the main one alone.
    let (of_third, _) = third.finish(None, "for third").await;
    let view = other.until(&all, |v| woken_for(v, &of_third) == 1).await;
    assert_eq!(woken_for(&view, &of_work), 1);
    let view = home.thread(&naming).await;
    assert_eq!(woken_for(&view, &of_third), 0);

    // An Arc of a Project its Person trusts no longer opens no turn.
    let trust = json!({ "project": home.project, "trusted": false });
    work.call_in(None, work.person(), "projects.trust", trust)
        .await
        .unwrap();
    let (again, _) = work.finish(None, "once more").await;
    let (control, _) = third.finish(None, "control").await;
    other.until(&all, |v| woken_for(v, &control) == 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(woken_for(&home.thread(&naming).await, &again), 0);
}

/// A new Arc is one write (#3299): the Task, its first message, its kind,
/// what it hears and the name its Person gave it, which no turn takes over.
/// It is woken as any Arc, and its command sent again makes no other.
#[tokio::test]
async fn a_new_arc_is_one_from_its_first_message_with_the_name_it_was_given() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;

    let words = "watch over work";
    let asked = |title: &str| {
        let arc = json!({ "hears": [work.project], "title": title });
        json!({ "harness": home.harness, "text": words, "arc": arc })
    };
    let command = CommandId::new();
    let start = || {
        let (project, params) = (Some(home.project), asked("Work arc"));
        let kernel = &home.kernel;
        kernel.call(home.person(), "agents.send", project, Some(command), params)
    };
    let sent = start().await.unwrap();
    let arc = sent["task"].clone();
    let card = home.listed(&arc).await.thread;
    assert_eq!(
        (card.kind, card.title.as_str()),
        (TaskKind::Arc, "Work arc")
    );
    assert_eq!(start().await.unwrap()["task"], arc);
    assert_eq!(home.threads().await.threads.len(), 2);

    // It is said to be an Arc once, and never stood as a Task; nor is it
    // told of becoming one.
    let facts = home.events_of(&arc, "thread.kind").await;
    assert_eq!(facts.len(), 1, "{facts:?}");
    assert_eq!(facts[0]["kind"], "arc");
    let view = home.until(&arc, |v| !ongoing(v, &sent["turn"])).await;
    assert!(notices(&view).is_empty(), "{:?}", notices(&view));

    // A Task of the Project it asked for wakes it, and it keeps its name.
    let news = json!({ "tasks": "project", "project": work.project });
    asks(&home, &arc, news).await;
    let (task, _) = work.finish(None, "for work").await;
    let woken = |v: &ThreadView| {
        woken_for(v, &task) == 1 && v.turns.iter().all(|t| t.state == TurnState::Done)
    };
    let view = home.until(&arc, woken).await;
    assert_eq!(view.thread.title, "Work arc");

    // The name its first words give it anyway is its Person's too, and is
    // no rename (#3896).
    let sent = home.call(home.person(), "agents.send", asked(words)).await;
    let card = home.listed(&sent.unwrap()["task"]).await.thread;
    assert_eq!((card.title.as_str(), card.was), (words, None));
    // With none it starts as any Task does, for its first turn to name.
    let unnamed = json!({ "harness": home.harness, "text": words, "arc": {} });
    let sent = home.call(home.person(), "agents.send", unnamed).await;
    let arc = sent.unwrap()["task"].clone();
    assert_eq!(home.listed(&arc).await.thread.kind, TaskKind::Arc);
    let started = home.events_of(&arc, "thread.started").await;
    assert_eq!(started[0]["title"], words);
}

/// A Person's first Arc, as the window makes it with their first message
/// to the line "Arc" (#3892; ADR 0185, decision 3; ADR 0187, decision 1):
/// a trusted Project "Arc", then the Arc in it, naming nothing to hear. It
/// is their main one and hears every Project. The Project's command sent
/// again, as after a first message refused, answers the same Project;
/// another command is refused, so the window keeps its command.
#[tokio::test]
async fn a_persons_first_arc_lives_in_arc_is_main_and_hears_every_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let person = work.person();
    let command = CommandId::new();
    let create = || {
        let params = json!({ "name": "Arc", "trusted": true });
        let kernel = &work.kernel;
        kernel.call(person, "projects.create", None, Some(command), params)
    };
    let made = create().await.unwrap();
    assert_eq!(
        (&made["name"], &made["trusted"]),
        (&json!("Arc"), &json!(true))
    );
    assert_eq!(create().await.unwrap()["id"], made["id"]);
    let again = json!({ "name": "Arc", "trusted": true });
    let refused = work.call_in(None, person, "projects.create", again).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);

    let home = work.of(serde_json::from_value(made["id"].clone()).unwrap());
    let arc = json!({ "title": "Arc" });
    let first = json!({ "harness": home.harness, "text": "I work on Banda", "arc": arc });
    let sent = home.call(person, "agents.send", first).await.unwrap();
    let arc = sent["task"].clone();
    let view = home.until(&arc, |v| v.thread.main).await;
    assert_eq!(
        (view.thread.kind, view.thread.title.as_str()),
        (TaskKind::Arc, "Arc")
    );

    // A Task of any Project wakes it.
    let (task, _) = work.finish(None, "for work").await;
    home.until(&arc, |v| woken_for(v, &task) == 1).await;
}

/// A new Arc refused leaves nothing: no Task, no message, no Copy. A
/// Person starts one, with `Trust`, in a Project they trust, and names no
/// Task; no Agent does, their main Arc's neither.
#[tokio::test]
async fn a_new_arc_refused_leaves_no_task_and_no_copy() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (person, here) = (world.person(), world.project);
    let (main, _) = world.finish(None, "all of it").await;
    make_arc(&world, &main, None).await;
    world.until(&main, |v| v.thread.main).await;
    let its_agent = Participant::Agent(world.listed(&main).await.agent);
    let (tasks, posted) = (
        world.threads().await.threads.len(),
        world.facts("message.posted").await.len(),
    );
    let new = json!({ "harness": world.harness, "text": "watch", "copy": true, "arc": {} });
    let left = async |refused: Result<Value, banda_kernel::Refusal>, code: Code| {
        let refused = refused.unwrap_err();
        assert_eq!(refused.code, code, "{refused:?}");
        assert_eq!(world.threads().await.threads.len(), tasks, "{refused:?}");
        assert_eq!(world.facts("message.posted").await.len(), posted);
        assert!(world.copies().await.is_empty(), "{refused:?}");
    };

    let by_main = world.by_pass(its_agent, "agents.send", new.clone()).await;
    left(by_main, Code::Forbidden).await;
    let stranger = Participant::Person(PersonId::new());
    let by_stranger = world.call(stranger, "agents.send", new.clone()).await;
    left(by_stranger, Code::Forbidden).await;
    let named = json!({ "thread": main, "text": "watch", "arc": {} });
    let of_a_task = world.call(person, "agents.send", named).await;
    left(of_a_task, Code::Invalid).await;
    // A name too long is refused before its Copy is made.
    let mut long = new.clone();
    long["arc"] = json!({ "title": "a".repeat(121) });
    let too_long = world.call(person, "agents.send", long).await;
    left(too_long, Code::Invalid).await;
    let trust = json!({ "project": here, "trusted": false });
    (world.call_in(None, person, "projects.trust", trust).await).unwrap();
    let untrusted = world.call(person, "agents.send", new).await;
    left(untrusted, Code::Forbidden).await;
}

/// An Arc a message brought back from the Archive is woken as before it
/// was put there (#3197).
#[tokio::test]
async fn an_arc_a_message_brought_back_from_the_archive_is_woken_again() {
    let root = tempfile::tempdir().unwrap();
    let work = World::told_all(root.path()).await;
    let (home, _) = work.beside("Home").await;
    // The main Arc, which is never archived, is made first.
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    let (naming, _) = home.finish(None, "work's").await;
    make_arc(&home, &naming, Some(vec![work.project])).await;

    // Away, it is told of nothing; the main one, told of all, says when.
    home.archive(home.person(), &naming, true).await.unwrap();
    let (away, _) = work.finish(None, "while it is away").await;
    home.until(&main, |v| woken_for(v, &away) == 1).await;
    home.finish(Some(&naming), "are you there?").await;
    let (task, _) = work.finish(None, "for work").await;
    home.until(&naming, |v| woken_for(v, &task) == 1).await;
    assert_eq!(woken_for(&home.thread(&naming).await, &away), 0);
}

/// What its Person's `[arc] tells` lets in opens an Arc's turn (ADR 0207,
/// decision 2): with no file, `needs`, a Task that asks wakes it and one
/// that ends well does not; with `asked`, no Task's news does, and the
/// Arc's own wait still opens its turn.
#[tokio::test]
async fn an_arc_is_woken_only_for_the_news_its_person_said_it_tells() {
    let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let work = World::new_with(root.path(), agents).await;
    let (home, _) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    let asks = async || {
        let task = work.send(None, "choose a colour").await["task"].clone();
        work.until(&task, asking).await;
        task
    };

    let (first, _) = work.finish(None, "all done").await;
    let asked = asks().await;
    home.until(&arc, |v| woken_for(v, &asked) == 1).await;

    let file = config.path().join("agents.toml");
    std::fs::write(&file, "[arc]\ntells = \"asked\"\n").unwrap();
    let (done, _) = work.finish(None, "all done again").await;
    let asked = asks().await;
    let still = |v: &ThreadView| v.turns.iter().all(|t| !ongoing(v, &json!(t.id)));
    let turns = home.until(&arc, still).await.turns.len();
    let wait = json!({ "after": "0.01m" });
    (home.call(agent_of(&view), "agents.wait", wait))
        .await
        .unwrap();
    let view = home.until(&arc, |v| v.turns.len() > turns).await;
    // A turn that ended well, under `needs`, and anything under `asked`.
    let told = [&first, &done, &asked].map(|task| woken_for(&view, task));
    assert_eq!(told, [0, 0, 0]);
}

/// #4730: a turn that ends with a step of its Plan waiting for its Person
/// wakes an Arc at once, as that step, under `needs` too, though its
/// Person's card says Done until they see it; and an Arc that hears all is
/// told of it once, before they see it and after. Where their
/// `waits-in-inbox` is off, such a step holds nothing: it is a turn that
/// ended, which `needs` lets by.
#[tokio::test]
async fn an_arc_is_woken_at_once_and_once_by_a_plan_step_that_waits() {
    for (tells, holds) in [("needs", true), ("all", true), ("needs", false)] {
        let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let toml = format!("waits-in-inbox = {holds}\n[arc]\ntells = \"{tells}\"\n");
        std::fs::write(config.path().join("agents.toml"), toml).unwrap();
        let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
        let work = World::new_with(root.path(), agents).await;
        let (home, _) = work.beside("Home").await;
        let (arc, _) = home.finish(None, "keep it all in view").await;
        make_arc(&home, &arc, None).await;

        // Its Agent keeps a step for its Person as its turn goes on.
        let sent = work.send(None, "slow work").await;
        let task = sent["task"].clone();
        let agent = Participant::Agent(work.listed(&task).await.agent);
        let steps = json!([{ "text": "Amend it", "state": "waits", "needs": "Read #1" }]);
        (work.call(agent, "agents.plan", json!({ "steps": steps })))
            .await
            .unwrap();
        let case = format!("{tells}, holds {holds}");
        if holds {
            let view = home.until(&arc, |v| woken_for(v, &task) == 1).await;
            let id = task.as_str().unwrap();
            let line = agent_reads(&view)
                .into_iter()
                .find(|said| said.contains(id));
            let line = line.unwrap();
            assert!(
                line.contains("waits for your Person on a step of its Plan"),
                "{case}: {line}"
            );
        } else {
            work.ended(&sent).await;
        }

        // Seen, it stands Held, of the same turn: no Arc is told again.
        let read = json!({ "thread": task });
        work.call(work.person(), "agents.read", read).await.unwrap();
        let control = work.send(None, "choose a colour").await["task"].clone();
        let view = home.until(&arc, |v| woken_for(v, &control) == 1).await;
        assert_eq!(woken_for(&view, &task), usize::from(holds), "{case}");
    }
}

/// #5322: between a Person's answer and the turn that takes it a step of
/// the Plan that waits calls no one, whether they opened the Task or
/// answered from a notice: an Arc is told of the Question, and of the step
/// once that turn has ended.
#[tokio::test]
async fn a_plans_step_calls_no_one_between_an_answer_and_the_turn_that_takes_it() {
    for opened in [true, false] {
        let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let working = Working::new();
        let agents = (Agents::new(harnesses()).config_in(config.path().to_owned()))
            .counted_in(working.clone());
        let work = World::new_with(root.path(), agents).await;
        let (home, _) = work.beside("Home").await;
        let (arc, _) = home.finish(None, "keep it all in view").await;
        make_arc(&home, &arc, None).await;

        let sent = work.send(None, "slow work").await;
        let task = sent["task"].clone();
        let begun = |item: &Item| matches!(item.author, Participant::Agent(_));
        let view = work.until(&task, |v| v.items.iter().any(begun)).await;
        let steps = json!([{ "text": "Pick one", "state": "waits", "needs": "Answer me" }]);
        (work.call(agent_of(&view), "agents.plan", json!({ "steps": steps })))
            .await
            .unwrap();
        let item = work.asks(&task, "Which?").await;
        work.ended(&sent).await;
        home.until(&arc, |v| woken_for(v, &task) == 1).await;
        if opened {
            let read = json!({ "thread": task });
            work.call(work.person(), "agents.read", read).await.unwrap();
        }
        assert_eq!(stands_said(&work, &task).await["calls"], "asking");

        // The turn that takes their answer waits until the drain ends.
        let drain = working.drain();
        work.answers(item).await;
        let stands = stands_said(&work, &task).await;
        assert_ne!(stands["calls"], "held", "opened: {opened}");
        tokio::time::sleep(Duration::from_millis(300)).await;
        drop(drain);
        home.until(&arc, |v| woken_for(v, &task) >= 2).await;
        let control = work.send(None, "choose a colour").await["task"].clone();
        let view = home.until(&arc, |v| woken_for(v, &control) == 1).await;
        assert_eq!(woken_for(&view, &task), 2, "opened: {opened}");
    }
}
