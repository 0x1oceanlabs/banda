//! A move an Agent asked for goes once the Task rests, by what the Agent may
//! do then: the same where the engine started again since.

use super::*;

/// What `task` says of a move that did not go, where it is there and does.
fn said_stayed(engine: &Engine, project: &str, task: &Value) -> Option<String> {
    let ask = json!({ "thread": task }).to_string();
    let asked = [
        "call",
        "agents.task",
        "--params",
        &ask,
        "--project",
        project,
    ];
    // It may leave meanwhile.
    let read = banda(&engine.dir, &asked).output().unwrap();
    let view = serde_json::from_slice::<Value>(&read.stdout).ok()?["ok"].clone();
    let lines = view["items"].as_array()?.iter();
    let mut lines = lines.filter_map(|item| item["body"]["text"].as_str());
    let line = lines.find(|line| line.contains("did not move"));
    line.map(str::to_owned)
}

/// [`said_stayed`], once it does.
fn stayed(engine: &Engine, project: &str, task: &Value) -> String {
    let said = || said_stayed(engine, project, task);
    common::wait_for(Duration::from_secs(60), said).expect("why it did not move")
}

/// The Tasks of `project`.
fn tasks_of(engine: &Engine, project: &str) -> Vec<Value> {
    let listed = engine.banda(&["call", "agents.tasks", "--project", project]);
    let tasks = listed["ok"]["tasks"].as_array().unwrap().iter();
    tasks.map(|task| task["id"].clone()).collect()
}

/// What the owner's call of `method` in `project` answers.
fn owner(engine: &Engine, project: &str, method: &str, params: Value) -> Value {
    let params = params.to_string();
    engine.banda(&["call", method, "--params", &params, "--project", project])["ok"].clone()
}

/// A Task of `from` that works until it is stopped, whose move to the
/// Project `to` the one with the pass `pass` asks for: what sending its words
/// answered.
fn asked_for(engine: &Engine, (from, to): (&str, &str), pass: &Value) -> Value {
    let words = json!({ "harness": "fake", "text": "wait here" });
    let sent = owner(engine, from, "agents.send", words);
    let runs = || {
        let ask = json!({ "thread": sent["task"] });
        let task = owner(engine, from, "agents.task", ask);
        (task["turns"][0]["state"] == "running").then_some(())
    };
    common::wait_for(Duration::from_secs(30), runs).expect("it works");
    let to = json!({ "thread": sent["task"], "project": to }).to_string();
    let mut asked = under(engine, pass, &["call", "agents.move_to", "--params", &to]);
    let asked = asked.output().unwrap();
    assert!(asked.status.success(), "{asked:?}");
    sent
}

/// Waits until `task` is in `project`; whether it came to be.
fn comes_to(engine: &Engine, project: &str, task: &Value) -> bool {
    let there = || tasks_of(engine, project).contains(task).then_some(());
    common::wait_for(Duration::from_secs(60), there).is_some()
}

/// `engine` once what was `sent` in `project` works no more: it started again,
/// or their turns were stopped.
fn rests(engine: Engine, project: &str, sent: &[&Value], restarted: bool) -> Engine {
    if restarted {
        return Engine::start_served_in(engine.stop());
    }
    for sent in sent {
        let turn = json!({ "turn": sent["turn"] });
        owner(&engine, project, "agents.stop", turn);
    }
    engine
}

/// A new Project of `engine`, beside the one its Tasks are in.
fn another_project(engine: &Engine) -> String {
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Home"}"#]);
    made["ok"]["id"].as_str().unwrap().to_owned()
}

/// Of Tasks at work, each asked to move to another Project of the machine by
/// another's Agent, those move whose asker may move them as they come to rest.
/// The shell of a Harness process asked while its machine had one member; one
/// whose Person was removed since, and one whose is a viewer now, move none.
/// What stays is whole, and its Person moves it.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_goes_by_what_its_asker_may_do_as_the_task_rests() {
    for restarted in [false, true] {
        let engine = start_with_an_agent();
        let (work, _, _) = a_task(&engine);
        let home = another_project(&engine);
        let shells = engine.dir.path().join("shells.json");
        let asks = |pass: &Value| asked_for(&engine, (&work, &home), pass);
        let owners = passes_of(&engine);
        let of_shell = asks(&owners["process"]);
        let of_owner = asks(&owners["session"]);
        let mut of = Vec::new();
        for name in ["Ann", "Bob", "Cy"] {
            let mut session = comes_in_as(&engine, "member", name).await;
            std::fs::remove_file(&shells).unwrap();
            let hello = json!({ "harness": "fake", "text": "hello" });
            let sent = commanded(&mut session, "agents.send", Some(&work), hello).await;
            assert!(sent["ok"]["task"].is_string(), "{sent}");
            of.push(asks(&passes_of(&engine)["session"]));
        }
        let person = |name: &str| person_called(&engine, name);
        let removed = json!({ "person": person("Ann") }).to_string();
        engine.banda(&["call", "members.remove", "--params", &removed]);
        let lowered = json!({ "person": person("Bob"), "role": "viewer" }).to_string();
        engine.banda(&["call", "members.role", "--params", &lowered]);
        assert_eq!(tasks_of(&engine, &home), [] as [Value; 0], "all work still");

        let all = [&of_shell, &of_owner, &of[0], &of[1], &of[2]];
        let engine = rests(engine, &work, &all, restarted);
        // An engine that saw the shell's own session says it of the shell.
        let of_no_one = match restarted {
            true => "can't tell who requested this move",
            false => "can't tell who's using this shell",
        };
        for (sent, says) in [
            (&of_shell, of_no_one),
            (&of[0], "Only a member of this machine may do this."),
            (&of[1], ONLY_READS),
        ] {
            let line = stayed(&engine, &work, &sent["task"]);
            assert!(line.contains(says), "restarted: {restarted}: {line}");
            assert!(tasks_of(&engine, &work).contains(&sent["task"]));
        }
        let is_there = |sent: &Value| comes_to(&engine, &home, &sent["task"]);
        for sent in [&of_owner, &of[2]] {
            assert!(is_there(sent), "restarted: {restarted}: {sent}");
        }
        let to = json!({ "thread": of[0]["task"], "project": home });
        owner(&engine, &work, "agents.move_to", to);
        assert!(is_there(&of[0]), "its Person moves it");
    }
}

/// The shell of a Harness process asked while its machine had never had a
/// second member. Beside none now, it moves nothing all the same once one was
/// here, in the same run of the engine and after it started again.
#[tokio::test(flavor = "multi_thread")]
async fn a_shell_s_move_stays_once_its_machine_had_another_member() {
    for restarted in [false, true] {
        let engine = start_with_an_agent();
        let (work, _, _) = a_task(&engine);
        let home = another_project(&engine);
        let sent = asked_for(&engine, (&work, &home), &passes_of(&engine)["process"]);
        comes_in_as(&engine, "member", "Ann").await;
        let removed = json!({ "person": person_called(&engine, "Ann") }).to_string();
        engine.banda(&["call", "members.remove", "--params", &removed]);
        let engine = rests(engine, &work, &[&sent], restarted);
        let line = stayed(&engine, &work, &sent["task"]);
        assert!(line.contains("can't tell"), "{restarted}: {line}");
        assert_eq!(tasks_of(&engine, &home), [] as [Value; 0]);
    }
}

/// An Agent whose own Task left before the one it asked for rests moves that
/// one as a shell does: nothing here says any more for whom it works, though
/// the engine heard it before.
#[tokio::test(flavor = "multi_thread")]
async fn one_whose_own_task_left_moves_nothing_beside_another_member() {
    for (another, restarted) in [(true, false), (true, true), (false, false), (false, true)] {
        let engine = start_with_an_agent();
        let (work, first, _) = a_task(&engine);
        let home = another_project(&engine);
        let sent = asked_for(&engine, (&work, &home), &passes_of(&engine)["session"]);
        if another {
            comes_in_as(&engine, "member", "Ann").await;
        }
        let to = json!({ "thread": first, "project": home });
        owner(&engine, &work, "agents.move_to", to);
        let left = || (!tasks_of(&engine, &work).contains(&first)).then_some(());
        common::wait_for(Duration::from_secs(60), left).expect("its own left");
        let engine = rests(engine, &work, &[&sent], restarted);
        let case = format!("another: {another}, restarted: {restarted}");
        if another {
            let line = stayed(&engine, &work, &sent["task"]);
            assert!(line.contains("can't tell who requested"), "{case}: {line}");
        } else {
            assert!(comes_to(&engine, &home, &sent["task"]), "{case}");
        }
    }
}

/// The store of `project`, as a hand writes it.
fn store_of(dir: &tempfile::TempDir, project: &str) -> rusqlite::Connection {
    let data = dir.path().join("data/projects").join(project);
    let store = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
    store.busy_timeout(Duration::from_secs(10)).unwrap();
    store
}

/// See [`cut_short`].
#[tokio::test(flavor = "multi_thread")]
async fn a_move_cut_short_once_it_landed_ends_there() {
    cut_short(true).await;
}

/// See [`cut_short`]. Two tests, so that they run beside each other.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_cut_short_before_it_landed_is_judged_anew() {
    cut_short(false).await;
}

/// A move cut short between its two writes, or before the first, whose asker
/// may move nothing since: a shell of a machine that has a second member by
/// then, and a member with words of theirs, a viewer by then or none. Where it
/// landed it ends, the Task in one Project, its words there once and theirs;
/// where what a removed one had waiting ended there first, the copy is another
/// by then, so both stay and it says so. Where it had not landed, it is judged
/// anew, and the Task stays whole where it was.
async fn cut_short(landed: bool) {
    const WORDS: &str = "go on in there";
    for asker in ["shell", "viewer", "removed"] {
        let by_shell = asker == "shell";
        let mut engine = start_with_an_agent();
        let (work, _, _) = a_task(&engine);
        let home = another_project(&engine);
        let sent = if by_shell {
            asked_for(&engine, (&work, &home), &passes_of(&engine)["process"])
        } else {
            let mut ann = comes_in_as(&engine, "member", "Ann").await;
            let words = json!({ "harness": "fake", "text": "wait here" });
            let sent = commanded(&mut ann, "agents.send", Some(&work), words).await["ok"].clone();
            let to = json!({ "thread": sent["task"], "project": home, "message": WORDS });
            let asked = commanded(&mut ann, "agents.move_to", Some(&work), to).await;
            assert!(asked["error"].is_null(), "{asked}");
            sent
        };

        // The write by which it leaves never ends, or that by which it lands.
        let (stuck, write) = match landed {
            true => (&work, "DELETE"),
            false => (&home, "INSERT"),
        };
        let forever = vec!["(SELECT 1 UNION SELECT 2)"; 40].join(", ");
        let trigger = format!(
            "CREATE TRIGGER stuck BEFORE {write} ON agents_threads
             BEGIN SELECT count(*) FROM {forever}; END;"
        );
        store_of(&engine.dir, stuck)
            .execute_batch(&trigger)
            .unwrap();
        owner(
            &engine,
            &work,
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        );
        let is_in =
            |engine: &Engine, project: &str| tasks_of(engine, project).contains(&sent["task"]);
        let began = || {
            let marked = "SELECT count(*) FROM agents_moves WHERE landings <> '[]'";
            let marked = store_of(&engine.dir, &work).query_row(marked, [], |row| row.get(0));
            (marked == Ok(1) && is_in(&engine, &home) == landed).then_some(())
        };
        common::wait_for(Duration::from_secs(60), began).expect("it began");
        assert!(is_in(&engine, &work), "and has not left");
        if by_shell {
            comes_in_as(&engine, "member", "Bob").await;
        } else {
            let ann = person_called(&engine, "Ann");
            let (method, change) = match asker {
                "removed" => ("members.remove", json!({ "person": ann })),
                role => ("members.role", json!({ "person": ann, "role": role })),
            };
            engine.banda(&["call", method, "--params", &change.to_string()]);
        }
        engine.child.kill().unwrap();

        let dir = engine.stop();
        let drop = "DROP TRIGGER stuck";
        store_of(&dir, stuck).execute_batch(drop).unwrap();
        // Started again much later: what tells that it landed is still there.
        let long_ago = "UPDATE agents_landed SET at = 0";
        store_of(&dir, &home).execute_batch(long_ago).unwrap();
        let engine = Engine::start_served_in(dir);
        let case = format!("landed: {landed}, by the {asker}");
        if !landed {
            let line = stayed(&engine, &work, &sent["task"]);
            assert!(is_in(&engine, &work), "{case}: {line}");
            assert!(!is_in(&engine, &home), "{case}: {line}");
            assert!(!line.contains("Check Home"), "{case}: {line}");
            continue;
        }
        if asker == "removed" {
            let ended = || {
                let says = said_stayed(&engine, &work, &sent["task"]).is_some();
                (says || !is_in(&engine, &work)).then_some(())
            };
            common::wait_for(Duration::from_secs(60), ended).expect(&case);
            if let Some(line) = said_stayed(&engine, &work, &sent["task"]) {
                // Nothing beside it, as to move it again would be wrong.
                let copy = "This Task did not move to Home. Check Home for a copy of this Task \
                            before trying again.";
                assert_eq!(line, copy, "{case}");
            }
        } else {
            let left = || (!is_in(&engine, &work)).then_some(());
            common::wait_for(Duration::from_secs(60), left).expect(&case);
        }
        let ask = json!({ "thread": sent["task"] });
        let there = owner(&engine, &home, "agents.task", ask);
        let said = |words: &str| -> Vec<Value> {
            let items = there["items"].as_array().unwrap().iter();
            let said = items.filter(|one| one["body"]["text"] == words);
            said.map(|one| one["author"].clone()).collect()
        };
        let (first, said) = (said("wait here"), said(WORDS));
        assert_eq!(said.len(), usize::from(!by_shell), "{case}: {there}");
        assert!(said.iter().all(|by| *by == first[0]), "{case}: {there}");
    }
}

/// A move that lands, and whose Task then may not leave, in one run of the
/// engine: its copy is taken back out, and the line says why; where it may not
/// be taken out either, both stay, and the line says to look for the copy and
/// nothing else, as to move the Task again would be wrong.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_whose_copy_stays_says_only_to_look_for_it() {
    for stays in [false, true] {
        let engine = start_with_an_agent();
        let (work, _, _) = a_task(&engine);
        let home = another_project(&engine);
        let sent = asked_for(&engine, (&work, &home), &passes_of(&engine)["session"]);
        let held = "CREATE TRIGGER held BEFORE DELETE ON agents_threads
                    BEGIN SELECT RAISE(ABORT, 'held'); END;";
        for project in [Some(&work), stays.then_some(&home)].into_iter().flatten() {
            store_of(&engine.dir, project).execute_batch(held).unwrap();
        }
        let engine = rests(engine, &work, &[&sent], false);
        let line = stayed(&engine, &work, &sent["task"]);
        assert!(tasks_of(&engine, &work).contains(&sent["task"]));
        let copy = tasks_of(&engine, &home).contains(&sent["task"]);
        assert_eq!(copy, stays, "{line}");
        let look = "This Task did not move to Home. Check Home for a copy of this Task before \
                    trying again.";
        assert_eq!(line == look, stays, "{line}");
        assert_eq!(line.contains("Check Home"), stays, "{line}");
    }
}
