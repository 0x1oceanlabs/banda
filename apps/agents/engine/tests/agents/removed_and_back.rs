//! What is from before and what is new of one who was removed and is a member
//! again (#5369), whatever the clocks say and wherever a Task came from.

use super::removals_that_fail::{
    removed_and_back, removed_and_back_at, with_hers_waiting, with_none_of_hers,
};
use super::*;

const DAY: i64 = 86_400_000;

/// Has all `root`'s Tasks say they were `later` than they were, as by a clock
/// that was set since.
fn by_another_clock(root: &Path, later: i64) {
    let moved = format!(
        "UPDATE agents_turns SET created_at = created_at + {later},
             started_at = started_at + {later};
         UPDATE agents_items SET at = at + {later};
         UPDATE agents_waits SET set_at = set_at + {later};"
    );
    by_hand(root, &moved);
}

/// Has all that `task` has by now be from before for `ann`, as her removal and
/// coming back leave it.
fn ended_before(root: &Path, task: &Value, ann: PersonId) {
    let before = store_of(root).execute(
        "INSERT INTO agents_before (thread, person, item, turn) VALUES (?1, ?2,
             (SELECT max(rowid) FROM agents_items), (SELECT max(rowid) FROM agents_turns))",
        [task.as_str().unwrap(), &ann.to_string()],
    );
    assert_eq!(before.unwrap(), 1);
}

/// A machine's clock is set back, or ahead, before its member is removed, or
/// once they are one again: what they had waiting is over all the same, and
/// what they write since goes on, with the answer to what it asks.
#[test]
fn a_clock_that_was_set_makes_nothing_old_new_nor_new_old() {
    for clocks in [(DAY, 0), (DAY, DAY), (0, DAY), (-DAY, 0)] {
        let root = tempfile::tempdir().unwrap();
        let (root, ann) = (root.path(), PersonId::new());
        let (owner, project, cut, waits) = with_hers_waiting(root, ann);
        let (rows, facts) = clocks;
        by_another_clock(root, rows);
        removed_and_back_at(root, owner, ann, banda_kernel::now_ms() + facts);

        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
            let task = &cut["task"];
            let view = world.thread(task).await;
            for over in [&cut, &waits] {
                let stands = state(&view, &over["turn"]);
                assert_eq!(stands, Some(TurnState::Stopped), "{clocks:?}");
            }
            world.until_waits(task, 0).await;

            let hers = Participant::Person(ann);
            let sent = world.write(hers, Some(task), "I am back").await.unwrap();
            let view = world.ended(&sent).await;
            assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
            let asks = json!({ "harness": "fake", "text": "hello there" });
            let asked = world.by_its_agent(task, "agents.send", asks).await.unwrap();
            world.ended(&asked).await;
            let answered = |v: &ThreadView| {
                let last = v.turns.last().unwrap();
                json!(last.id) != sent["turn"] && last.state == TurnState::Done
            };
            world.until(task, answered).await;
        });
    }
}

/// A member is removed and is one again twice, each time while the Project is
/// closed, and a clock that was set back says one time of all four: what they
/// sent between the two is over as what was before the first is.
#[test]
fn a_second_removal_at_the_time_of_the_first_ends_what_was_sent_between() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project, _, before) = with_hers_waiting(root, ann);
    let at = banda_kernel::now_ms();
    removed_and_back_at(root, owner, ann, at);
    let first = tokio::runtime::Runtime::new().unwrap();
    let (task, between) = first.block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let view = world.thread(&before["task"]).await;
        assert_eq!(state(&view, &before["turn"]), Some(TurnState::Stopped));
        with_one_waiting(&world, Participant::Person(ann)).await
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    removed_and_back_at(root, owner, ann, at);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let view = world.thread(&task).await;
        assert_eq!(state(&view, &between["turn"]), Some(TurnState::Stopped));
    });
}

/// A Task of `hers` in `world`, held, and the message that waits in it.
async fn with_one_waiting(world: &World, hers: Participant) -> (Value, Value) {
    let runs = world.write(hers, None, "wait here").await.unwrap();
    let task = &runs["task"];
    let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
    world.until(task, works).await;
    let waits = world.write(hers, Some(task), "then this").await.unwrap();
    world.on_turn("agents.stop", &runs["turn"]).await.unwrap();
    world.ended(&runs).await;
    (task.clone(), waits)
}

/// What `comes` in `task`, which moved to `world`, waits there still once
/// `hers` first word there was sent, and goes on.
async fn goes_on_there(world: &World, hers: Participant, task: &Value, comes: &Value) {
    let sent = world.write(hers, None, "I am back").await.unwrap();
    world.ended(&sent).await;
    let view = world.thread(task).await;
    assert_eq!(state(&view, &comes["turn"]), Some(TurnState::Queued));
    let resume = json!({ "thread": task });
    world.call(hers, "agents.resume", resume).await.unwrap();
    let view = world.ended(comes).await;
    assert_eq!(state(&view, &comes["turn"]), Some(TurnState::Done));
}

/// A Task of one who was removed here and is a member again comes from another
/// machine, whose clock is a day ahead, or behind: what waits in it is as new
/// as its coming, and goes on, though it is the first of theirs here at all.
/// What they had here from before does not.
#[test]
fn what_comes_from_a_machine_of_another_clock_is_as_new_as_its_coming() {
    for (clock, had) in [(DAY, true), (-DAY, true), (-DAY, false)] {
        let [here, there] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        let (here, there, ann) = (here.path(), there.path(), PersonId::new());
        let (owner, project, before) = if had {
            let (owner, project, cut, waits) = with_hers_waiting(here, ann);
            (owner, project, vec![cut, waits])
        } else {
            let (owner, project) = with_none_of_hers(here, ann);
            (owner, project, Vec::new())
        };
        removed_and_back(here, owner, ann);
        let (theirs, project_there) = with_none_of_hers(there, ann);

        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let carried = || carried_by(&given().0, false);
            let from = opened_with(there, theirs, project_there, carried()).await;
            let to = opened_with(here, owner, project, carried()).await;
            let hers = Participant::Person(ann);
            let (task, comes) = with_one_waiting(&from, hers).await;
            by_another_clock(there, clock);
            // She brings it, so it is hers here; another's would be theirs.
            let names = ["m1pro", "devbox"];
            (move_across_by(hers, (&from, &to), &task, names).await).unwrap();
            goes_on_there(&to, hers, &task, &comes).await;
            for over in &before {
                let view = to.thread(&over["task"]).await;
                assert_eq!(state(&view, &over["turn"]), Some(TurnState::Stopped));
            }
        });
    }
}

/// A Task of one who is a member again comes from another Project to one made
/// since, where nothing of theirs was yet: what waits in it goes on there.
#[test]
fn what_comes_from_another_project_is_as_new_as_its_coming() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project) = with_none_of_hers(root, ann);
    removed_and_back(root, owner, ann);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let work = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let (home, _) = work.beside("Home").await;
        let hers = Participant::Person(ann);
        let (task, comes) = with_one_waiting(&work, hers).await;
        let moved = work.move_to(work.person(), &task, home.project).await;
        moved.unwrap();
        goes_on_there(&home, hers, &task, &comes).await;
    });
}

/// The answer to what one asked another Project's Task before they were removed
/// starts nothing where their Task went since: its entry alone says it came.
/// So it is where the owner brought it from another machine, as theirs.
#[test]
fn an_answer_to_what_was_asked_before_starts_nothing_where_its_task_went() {
    for (over, brought) in [(false, false), (true, false), (true, true)] {
        let root = tempfile::tempdir().unwrap();
        let (root, ann) = (root.path(), PersonId::new());
        let (owner, project) = with_none_of_hers(root, ann);
        let whose = Participant::Person(if brought { owner } else { ann });
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
            let [(home, _), (other, _)] = [world.beside("Home").await, world.beside("Other").await];
            let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
            let (theirs, _) = home.finish(None, "hello").await;
            let asks = world.write(whose, None, "wait here").await.unwrap();
            let task = &asks["task"];
            world.until(task, works).await;
            let ask = json!({ "thread": theirs, "project": home.project, "text": "wait here" });
            (world.by_its_agent(task, "agents.send", ask).await).unwrap();
            home.until(&theirs, works).await;
            world.rests(task).await;
            // As her removal and coming back leave it.
            if over {
                let (sql, _) = store_in(root, project);
                let over = sql.execute("UPDATE agents_asked SET over = 1", []);
                assert_eq!(over.unwrap(), 1);
            }
            let moved = world.move_to(world.person(), task, other.project).await;
            moved.unwrap();
            home.steer(&theirs, "go on").await;
            let view = other.until(task, sent_stand(1, "(Answered)")).await;
            assert_eq!(view.turns.len(), if over { 1 } else { 2 });
        });
    }
}

/// The Arc of one who is a member again goes on with what it had, held till
/// they write in it where their removal was heard: its times, what it asked to
/// be told of, and what waits in it. What it left for another machine is over.
#[test]
fn an_arc_of_one_who_is_a_member_again_waits_on() {
    for heard in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let (root, ann) = (root.path(), PersonId::new());
        let runtime = || tokio::runtime::Runtime::new().unwrap();
        let (owner, project) = with_none_of_hers(root, ann);
        let machine = root.join(".machine");
        let hers = Participant::Person(ann);

        let second = runtime();
        let (arc, waits) = second.block_on(async {
            let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
            let began = world.write(hers, None, "all of it").await.unwrap();
            world.ended(&began).await;
            let arc = began["task"].clone();
            let turned = json!({ "task": arc, "arc": true });
            arc_asked(&world, hers, project, turned).await.unwrap();
            for on in [
                json!({ "after": "0.05m", "to": "look again" }),
                json!({ "after": "1h", "to": "look later" }),
                json!({ "tasks": "started" }),
            ] {
                let waits = world.by_its_agent(&arc, "agents.wait", on).await;
                waits.unwrap();
            }
            let runs = world.write(hers, Some(&arc), "wait here").await.unwrap();
            let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
            world.until(&arc, works).await;
            let waits = world.write(hers, Some(&arc), "then this").await.unwrap();
            world.on_turn("agents.stop", &runs["turn"]).await.unwrap();
            world.until(&arc, |v| v.held).await;
            let left = "INSERT INTO agents_queued (id, key, person, at) VALUES ('q', 'q', ?1, 1)";
            store_of(root).execute(left, [ann.to_string()]).unwrap();
            if heard {
                world.removes(ann).await;
                let stopped = "SELECT stopped FROM agents_queued WHERE id = 'q'";
                let ended = || {
                    let sql = store_of(root);
                    sql.query_row(stopped, [], |row| row.get::<_, bool>(0))
                };
                while !ended().unwrap() {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }
            (arc, waits)
        });
        second.shutdown_timeout(Duration::from_secs(5));
        let_go(root);
        if !heard {
            roles::write_role(&machine, owner, ann, Value::Null);
        }
        roles::write_role(&machine, owner, ann, json!("member"));

        runtime().block_on(async {
            let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
            let sent = world.write(hers, Some(&arc), "I am back").await.unwrap();
            // On a slow machine its time came first, and the fake agent waits
            // on at a time's words.
            let over = |v: &ThreadView| state(v, &sent["turn"]) == Some(TurnState::Done);
            let timed = |v: &ThreadView| {
                let mut runs = v.turns.iter().filter(|t| t.state == TurnState::Running);
                runs.any(|turn| !turn.by_person)
            };
            let view = world.until(&arc, |v| over(v) || timed(v)).await;
            if !over(&view) {
                let on = json!({ "thread": arc, "text": "go on", "steer": true });
                world.call(hers, "agents.send", on).await.unwrap();
                world.ended(&sent).await;
            }
            let view = world.ended(&waits).await;
            assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Done));
            let came = |v: &ThreadView| {
                let mut read = agent_reads(v).into_iter();
                read.any(|read| read.starts_with("Your time came"))
            };
            world.until(&arc, came).await;
            // Though it be a Task again: nothing in it is from before.
            let marks = "SELECT EXISTS (SELECT 1 FROM agents_gone WHERE person = ?1),
                 EXISTS (SELECT 1 FROM agents_before WHERE person = ?1 AND thread = ?2)";
            let marks = store_of(root).query_row(
                marks,
                [ann.to_string().as_str(), arc.as_str().unwrap()],
                |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?)),
            );
            assert_eq!(marks.unwrap(), (true, false));
            let on = world.listed(&arc).await.waits;
            for waits in ["after 1h", "started"] {
                assert!(on.iter().any(|on| on.subject == waits), "{on:?}");
            }
            let stopped = "SELECT stopped FROM agents_queued WHERE id = 'q'";
            let stopped = store_of(root).query_row(stopped, [], |row| row.get::<_, bool>(0));
            assert!(stopped.unwrap());
        });
    }
}

/// The answer to what one asked a Task of the Project before they were removed
/// starts nothing once they are a member again, though another's turn ran in
/// their Task since, also where the Agent asked with no turn at work. One to
/// what a turn that ran on asked since is told.
#[test]
fn an_answer_to_what_was_asked_before_starts_nothing_though_another_wrote_since() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project) = with_none_of_hers(root, ann);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        let works = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
        for (in_a_turn, since) in [(true, false), (false, false), (true, true)] {
            let began = world.write(hers, None, "wait here").await.unwrap();
            let task = &began["task"];
            world.until(task, works).await;
            if !in_a_turn {
                world.steer(task, "go on").await;
                world.ended(&began).await;
            }
            // As her removal and coming back leave it, with that turn at work.
            if since {
                ended_before(root, task, ann);
            }
            let asks = json!({ "harness": "fake", "text": "wait here" });
            let asked = world.by_its_agent(task, "agents.send", asks).await.unwrap();
            world.until(&asked["task"], works).await;
            if in_a_turn {
                world.steer(task, "go on").await;
                world.ended(&began).await;
            }
            if !since {
                ended_before(root, task, ann);
            }
            let (_, view) = world.finish(Some(task), "the owner's").await;
            assert_eq!(view.turns.len(), 2);
            world.steer(&asked["task"], "go on").await;
            world.ended(&asked).await;
            // The fake agent waits where a Task named so answers.
            let view = match since {
                true => go_on(&world, task, 3).await,
                false => world.until(task, settled(2)).await,
            };
            let mut states = view.turns.iter().map(|turn| turn.state);
            let done = states.all(|state| state == TurnState::Done);
            assert!(done, "{:?}", texts(&view));
        }
    });
}

/// The first word of one who is a member again to a Project made since, which
/// their Agent sends from another, is new there.
#[test]
fn an_agents_first_word_to_a_project_made_since_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project) = with_none_of_hers(root, ann);
    removed_and_back(root, owner, ann);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let work = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let (home, _) = work.beside("Home").await;
        let (theirs, _) = home.finish(None, "hi there").await;
        let hers = work.write(Participant::Person(ann), None, "hello").await;
        let hers = hers.unwrap();
        work.ended(&hers).await;
        let ask = json!({ "thread": theirs, "project": home.project, "text": "count" });
        let sent = work.by_its_agent(&hers["task"], "agents.send", ask).await;
        let sent = sent.unwrap();
        let view = home.until(&theirs, settled(2)).await;
        assert_eq!(
            view.turns[1].state,
            TurnState::Done,
            "{sent} {:?}",
            texts(&view)
        );
        let answered = work.until(&hers["task"], settled(2)).await;
        assert_eq!(answered.turns[1].state, TurnState::Done);
    });
}

/// A message from before that waits once more, as a turn could not take it, is
/// new for one who changes it since they are a member again, and what comes of
/// its turn is; so it is as another writes anew what they changed then. Another who sends one now has it join no turn.
#[test]
fn a_message_from_before_that_one_changed_since_goes_on_with_what_it_asks() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let (owner, project) = with_none_of_hers(root, ann);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let hers = Participant::Person(ann);
        // Named so: the fake agent waits where a Task it hears from says to.
        let (task, _) = world.finish(None, "hello").await;
        let task = &task;
        world.waiting(Some(task)).await;
        let changed = world.send(Some(task), "as they say").await;
        let kept = world.write(hers, Some(task), "as I said").await.unwrap();
        let over = world.write(hers, Some(task), "as I said too").await;
        let over = over.unwrap();
        // Another's, which she changed then and they since.
        let theirs = world.send(Some(task), "as they wrote").await;
        let edits = |turn: &Value, text| json!({ "turn": turn["turn"], "text": text });
        let edit = edits(&theirs, "as she wrote");
        world.call(hers, "agents.edit", edit).await.unwrap();
        for turn in [&kept, &over, &theirs] {
            let turn = turn["turn"].as_str().unwrap();
            let put = format!("UPDATE agents_turns SET opener = 'requeue' WHERE id = '{turn}'");
            by_hand(root, &put);
        }
        // As her removal and coming back leave it, before those were put back.
        ended_before(root, task, ann);
        for (turn, text) in [(&changed, "as she says"), (&kept, "as I say")] {
            let edit = edits(turn, text);
            world.call(hers, "agents.edit", edit).await.unwrap();
        }
        let edit = edits(&theirs, "as they write");
        world
            .call(world.person(), "agents.edit", edit)
            .await
            .unwrap();
        world.on_turn("agents.steer", &over["turn"]).await.unwrap();
        world.steer(task, "go on").await;
        let view = world.ended(&theirs).await;
        for turn in [&changed, &kept, &theirs] {
            assert_eq!(state(&view, &turn["turn"]), Some(TurnState::Done));
        }
        assert_eq!(state(&view, &over["turn"]), Some(TurnState::Stopped));
        let asks = json!({ "harness": "fake", "text": "hello there" });
        let asked = world.by_its_agent(task, "agents.send", asks).await.unwrap();
        world.ended(&asked).await;
        let view = world.until(task, settled(7)).await;
        let last = view.turns.last().unwrap();
        assert_eq!(last.state, TurnState::Done, "{:?}", texts(&view));
    });
}
