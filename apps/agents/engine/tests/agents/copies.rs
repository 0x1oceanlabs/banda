use super::*;

/// A Task started in a Copy works there (ADR 0145): the Copy is made for
/// it, named by its first words, its Harness's session opens in the
/// Copy's folder, and what its Agent writes is there, not in the
/// Project's. Its Copy stays its own: no message changes it.
#[tokio::test]
async fn a_task_started_in_a_copy_works_in_its_copys_folder_not_the_projects() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish_in_a_copy("on disk").await;
    let copies = world.copies().await;
    let [copy] = copies.as_slice() else {
        panic!("one Copy: {copies:?}")
    };
    assert!(copy.name.starts_with("on-disk-"), "{copy:?}");
    assert_eq!(view.thread.copy.as_deref(), Some(copy.name.as_str()));
    let started = world.facts("thread.started").await;
    assert_eq!(started[0].payload["copy"], json!(copy.name));
    // Its shell wrote in the Copy, and the Project's folder has none of it.
    assert!(copy.folder.join("made.txt").is_file());
    assert!(!world.folder().await.join("made.txt").exists());

    // One that works in the Project's folder names no Copy, and makes none.
    let (plain, view) = world.finish(None, "hello").await;
    assert_eq!(view.thread.copy, None);
    assert_eq!(world.copies().await.len(), 1);
    // The list says each one's, a Task put off for Later too.
    let hour = banda_kernel::now_ms() + 3_600_000;
    (world.later(world.person(), &plain, Some(hour)).await).unwrap();
    let listed = world.threads().await.threads;
    let copy_of = |task: &Value| {
        let found = listed.iter().find(|one| json!(one.thread.id) == *task);
        found.unwrap().thread.copy.clone()
    };
    assert_eq!(copy_of(&thread), Some(copy.name.clone()));
    assert_eq!(copy_of(&plain), None);
    // A Copy is chosen as a Task starts.
    for task in [&thread, &plain] {
        let params = json!({ "thread": task, "text": "more", "copy": true });
        let refused = (world.call(world.person(), "agents.send", params))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    }
}

/// A Task whose Copy's folder was removed by hand goes on: its next turn
/// makes the Copy again from its branch, and works there.
#[tokio::test]
async fn a_task_whose_copy_was_removed_by_hand_goes_on_in_it_made_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish_in_a_copy("on disk").await;
    let copies = world.copies().await;
    let [copy] = copies.as_slice() else {
        panic!("one Copy: {copies:?}")
    };
    std::fs::remove_dir_all(&copy.folder).unwrap();

    let sent = world.send(Some(&thread), "on disk").await;
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"])
                .is_some_and(|s| s != TurnState::Queued && s != TurnState::Running)
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert!(copy.folder.join("of").is_file(), "made again");
    assert!(copy.folder.join("made.txt").is_file(), "and worked in");
    assert_eq!(world.copies().await, copies, "the same Copy");
}

/// The files a turn in a Copy changed are named from the Copy's folder,
/// the one its Task works in, as git there names them.
#[tokio::test]
async fn a_turn_in_a_copy_names_the_files_it_changed_from_the_copys_folder() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let params = json!({ "harness": world.harness, "text": "sub-agents edit", "copy": true });
    let sent = (world.call(world.person(), "agents.send", params))
        .await
        .unwrap();
    (world.until(&sent["task"], |v| {
        !ongoing(v, &sent["turn"]) && lanes_ended(v, 1)
    }))
    .await;
    let params = json!({ "thread": sent["task"], "turn": sent["turn"] });
    let changed = world.call(world.person(), "agents.changes", params).await;
    let changed = changed.unwrap();
    let paths: Vec<_> = (changed["files"].as_array().unwrap().iter())
        .map(|file| file["path"].clone())
        .collect();
    assert_eq!(paths, [json!("src/util.ts")], "{changed}");
}

/// A Task in a Copy goes to no other Project of this machine, as
/// `agents.may_move_here` says before the move's dialog lets it be asked; one
/// in the Project's folder may (ADR 0150, decision 4).
#[tokio::test]
async fn a_task_in_a_copy_may_not_move_to_another_project_here_and_says_so_before() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (copied, _) = world.finish_in_a_copy("hello there").await;
    let (plain, _) = world.finish(None, "hello").await;
    let may = |thread: &Value| {
        world.call(
            world.person(),
            "agents.may_move_here",
            json!({ "thread": thread }),
        )
    };
    let refused = may(&copied).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("Copy"), "{refused:?}");
    may(&plain).await.unwrap();
    let gone = may(&json!(banda_kernel::ProjectId::new()))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound);
}

/// A Project whose settings say so starts a new Task in a Copy when
/// nobody says where (ADR 0145, decision 1); one that says `copy: false`
/// works in the folder all the same, and where a Copy cannot be made the
/// Task starts in the folder.
#[tokio::test]
async fn a_new_task_starts_as_its_projects_settings_say_unless_it_is_said() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let set = json!({ "project": world.project, "starts_in_copy": true });
    let updated = (world.kernel)
        .call(
            world.person(),
            "projects.update",
            None,
            Some(CommandId::new()),
            set,
        )
        .await
        .unwrap();
    assert_eq!(updated["starts_in_copy"], true);

    let (_, view) = world.finish(None, "hello").await;
    assert!(view.thread.copy.is_some(), "as its Project says");
    let params = json!({ "harness": world.harness, "text": "hello", "copy": false });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world.thread(&sent["task"]).await;
    assert_eq!(view.thread.copy, None, "as it was said");
    // No Copy can be made here: in the folder, and no refusal.
    std::fs::write(world.folder().await.join("plain"), "").unwrap();
    let (_, view) = world.finish(None, "hello").await;
    assert_eq!(view.thread.copy, None);
}

/// The pass of a Task's session in a Copy names the Copy (ADR 0145,
/// decision 7), so what its Agent's tools ask of Banda acts there; the
/// process's, which every Task of its Harness shares, names none, and one
/// that works in the Project's folder names none either.
#[tokio::test]
async fn the_pass_of_a_session_in_a_copy_names_its_copy() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    let agents = (Agents::new(fake).piped(pipe)).idle_after(Duration::from_secs(5));
    let world = World::new_with(root.path(), agents).await;
    let copy_of = |which: &str| -> Option<String> {
        let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        let pass = told[which]["BANDA_TOKEN"].as_str().expect("a pass");
        world.kernel.caller(pass).expect("its caller").copy
    };
    let (_, view) = world.finish_in_a_copy("hello").await;
    let name = view.thread.copy.clone().expect("its Copy");
    assert_eq!(copy_of("session"), Some(name.clone()));
    assert_eq!(copy_of("process"), None);
    // Its Agent is told so (ADR 0165, decision 3).
    let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
    let in_copy = format!("It works in the Copy {name:?} of the Project's folder");
    assert!(
        told["prompt"].as_str().unwrap().contains(&in_copy),
        "{told}"
    );

    world.finish(None, "hello").await;
    assert_eq!(copy_of("session"), None);
}

/// A Copy this App made that no Task works in is found as its Project
/// opens (ADR 0145, decision 5): one whose Task's delete the engine's stop
/// cut short, or whose Task was never written. With nothing in it, it
/// goes; with work that is nowhere else, it stays. One a Task works in,
/// and one just made, are left.
#[test]
fn a_copy_no_task_works_in_is_removed_as_its_project_opens_unless_it_has_work() {
    let root = tempfile::tempdir().unwrap();
    // The Project's store, once the Project is there.
    let store = || project_data(root.path()).join("project.sqlite3");
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (_, clean) = world.finish_in_a_copy("hello").await;
            let (_, worked) = world.finish_in_a_copy("on disk").await;
            let (_, used) = world.finish_in_a_copy("hello again").await;
            let (_, fresh) = world.finish_in_a_copy("hello anew").await;
            let name = |view: &ThreadView| view.thread.copy.clone().unwrap();
            let names = [&clean, &worked, &used, &fresh].map(name);
            // As after a stop: the first two and the last have no Task,
            // and all but the last were made long ago.
            let sql = rusqlite::Connection::open(store()).unwrap();
            sql.busy_timeout(Duration::from_secs(5)).unwrap();
            let [clean, worked, used, fresh] = &names;
            sql.execute(
                "UPDATE agents_threads SET copy = NULL WHERE copy IN (?1, ?2, ?3)",
                [clean, worked, fresh],
            )
            .unwrap();
            // A Task written leaves nothing to settle.
            let kept: i64 = sql
                .query_row("SELECT COUNT(*) FROM agents_copies", [], |row| row.get(0))
                .unwrap();
            assert_eq!(kept, 0);
            let now = banda_kernel::now_ms();
            for (name, at) in [(clean, 0), (worked, 0), (used, 0), (fresh, now)] {
                sql.execute(
                    "INSERT INTO agents_copies (name, made_at) VALUES (?1, ?2)",
                    rusqlite::params![name, at],
                )
                .unwrap();
            }
            names
        },
        async |world, [clean, worked, used, fresh]| {
            let left = async || -> Vec<String> {
                let copies = world.copies().await;
                copies.into_iter().map(|copy| copy.name).collect()
            };
            for _ in 0..300 {
                if !left().await.contains(&clean) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let mut now = left().await;
            now.sort();
            let mut kept = vec![worked.clone(), used, fresh.clone()];
            kept.sort();
            assert_eq!(now, kept);
            // Each was settled once: the one kept for its work is the
            // Project's now, and the one just made waits.
            let sql = rusqlite::Connection::open(store()).unwrap();
            sql.busy_timeout(Duration::from_secs(5)).unwrap();
            for _ in 0..300 {
                let left: Vec<String> = sql
                    .prepare("SELECT name FROM agents_copies ORDER BY name")
                    .unwrap()
                    .query_map([], |row| row.get(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap();
                if left == [fresh.clone()] {
                    return;
                }
                assert!(left.contains(&fresh), "{left:?}");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("the Copy kept for its work, {worked}, was not settled");
        },
    );
}

/// The Copies `store` keeps as the App's to settle.
fn to_settle(store: &rusqlite::Connection) -> Vec<String> {
    let mut kept = (store.prepare("SELECT name FROM agents_copies")).unwrap();
    let names = kept.query_map([], |row| row.get(0)).unwrap();
    names.collect::<Result<_, _>>().unwrap()
}

/// A Copy nobody can say a Task works in, or not, is left as it is with
/// its record, which is what the sweep finds it by (#4094).
#[tokio::test]
async fn a_copy_the_store_cannot_judge_is_left_for_the_sweep() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (store, _) = store_in(root.path(), world.project);
    let rename = |from: &str, to: &str| {
        let sql = format!("ALTER TABLE agents_threads RENAME COLUMN {from} TO {to}");
        store.execute_batch(&sql).unwrap();
    };
    rename("copy", "away");
    let params = json!({ "harness": world.harness, "text": "hello", "copy": true });
    let refused = world.call(world.person(), "agents.send", params).await;
    assert!(refused.is_err());
    rename("away", "copy");
    let copies = world.copies().await;
    let names: Vec<_> = copies.into_iter().map(|copy| copy.name).collect();
    assert_eq!(names.len(), 1);
    assert_eq!(to_settle(&store), names);
}

/// A Copy that could not be removed as another git worked there, and not
/// for work in it, keeps its record too: the sweep tries again (#4094).
#[tokio::test]
async fn a_copy_not_removed_for_what_passes_is_left_for_the_sweep() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    std::fs::write(world.folder().await.join("locked"), "").unwrap();
    let (store, _) = store_in(root.path(), world.project);
    let cut = "CREATE TRIGGER cut BEFORE INSERT ON agents_threads
               BEGIN SELECT RAISE(ABORT, 'cut'); END";
    store.execute_batch(cut).unwrap();
    let params = json!({ "harness": world.harness, "text": "hello", "copy": true });
    let refused = world.call(world.person(), "agents.send", params).await;
    assert!(refused.is_err());
    let copies = world.copies().await;
    let names: Vec<_> = copies.into_iter().map(|copy| copy.name).collect();
    assert_eq!(names.len(), 1);
    assert_eq!(to_settle(&store), names);
}

/// A Task whose Copy cannot be made starts in the folder, though the
/// record of that Copy could not be let go of (#4094).
#[tokio::test]
async fn a_record_that_stays_hides_not_why_no_copy_was_made() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let set = json!({ "project": world.project, "starts_in_copy": true });
    let command = Some(CommandId::new());
    let update = (world.kernel).call(world.person(), "projects.update", None, command, set);
    update.await.unwrap();
    std::fs::write(world.folder().await.join("plain"), "").unwrap();
    let (store, _) = store_in(root.path(), world.project);
    let cut = "CREATE TRIGGER cut BEFORE DELETE ON agents_copies
               BEGIN SELECT RAISE(ABORT, 'cut'); END";
    store.execute_batch(cut).unwrap();
    let (_, view) = world.finish(None, "hello").await;
    assert_eq!(view.thread.copy, None);
    assert_eq!(to_settle(&store).len(), 1);
}

/// A send sent again that finds the Copy its first try made settles it as
/// one it made: refused, it leaves none. One that is not its own, though
/// named the same, stays; and so does one a Task works in (#4094).
#[tokio::test]
async fn a_send_sent_again_settles_the_copy_its_first_try_made() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let send = |command: CommandId| {
        let params = json!({ "harness": world.harness, "text": "hello", "copy": true });
        let (project, command) = (Some(world.project), Some(command));
        (world.kernel).call(person, "agents.send", project, command, params)
    };
    let (store, _) = store_in(root.path(), world.project);

    let cut = "CREATE TRIGGER cut BEFORE INSERT ON agents_threads
               BEGIN SELECT RAISE(ABORT, 'cut'); END";
    store.execute_batch(cut).unwrap();
    for first_try in [true, false] {
        let command = CommandId::new();
        let name = banda_kernel::copy_named("hello", &command.to_string());
        let made = json!({ "project": world.project, "name": name });
        let copy = (world.kernel).call(person, "projects.copy", None, Some(CommandId::new()), made);
        copy.await.unwrap();
        // What a try that ended there left: its Copy, and no Task.
        if first_try {
            let keep = "INSERT INTO agents_copies (name, made_at) VALUES (?1, 0)";
            store.execute(keep, [&name]).unwrap();
        }
        send(command).await.unwrap_err();
        let left = world.copies().await.iter().any(|copy| copy.name == name);
        assert_eq!(left, !first_try);
        assert_eq!(to_settle(&store), Vec::<String>::new());
    }

    store.execute_batch("DROP TRIGGER cut").unwrap();
    let command = CommandId::new();
    let sent = send(command).await.unwrap();
    world.ended(&sent).await;
    let copies = world.copies().await.len();
    assert_eq!(send(command).await.unwrap()["task"], sent["task"]);
    assert_eq!(world.copies().await.len(), copies);
    assert_eq!(to_settle(&store), Vec::<String>::new());
}

/// Deleting a Task removes its Copy when nothing would be lost; one with
/// work that is nowhere else stays, unless its Person says it goes too
/// (ADR 0145, decision 5). And a Task in a Copy does not move to another
/// Project.
#[tokio::test]
async fn deleting_a_task_removes_its_copy_only_when_nothing_is_lost_unless_its_person_says() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let gone = async |name: String| {
        for _ in 0..200 {
            if !world.copies().await.iter().any(|one| one.name == name) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        false
    };
    // Nothing in it: it goes with its Task.
    let (clean, view) = world.finish_in_a_copy("hello").await;
    let name = view.thread.copy.clone().unwrap();
    world.archive(person, &clean, true).await.unwrap();
    world.delete(person, &clean).await.unwrap();
    assert!(gone(name).await);

    // With work that is nowhere else: it stays, its folder too.
    let (worked, view) = world.finish_in_a_copy("on disk").await;
    let name = view.thread.copy.clone().unwrap();
    world.archive(person, &worked, true).await.unwrap();
    world.delete(person, &worked).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let kept = world.copies().await;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].folder.join("made.txt").is_file());

    // Its Person says it goes too.
    let (lost, view) = world.finish_in_a_copy("on disk").await;
    let name_lost = view.thread.copy.clone().unwrap();
    assert_ne!(name_lost, name);
    world.archive(person, &lost, true).await.unwrap();
    let ask = json!({ "thread": lost, "lose": true });
    world.call(person, "agents.delete", ask).await.unwrap();
    assert!(gone(name_lost).await);
}
