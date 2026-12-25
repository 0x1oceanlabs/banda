use super::*;

/// Codex keeps its journals in its own home: a Project's file takes those
/// of its Threads' sessions, and each waits in the data it lands in until
/// its Thread's turn, or its move, takes it (ADR 0184, decision 2; #4467).
// The CLI is the fake agent in a temporary directory.
#[cfg(unix)]
#[tokio::test]
async fn a_restored_codex_task_goes_on_with_the_journal_its_project_s_file_brought() {
    let [a, b, c, bin] = [(); 4].map(|()| tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let on = async |root: &Path| World::new_on(root, two_codex_accounts(root, &cli), "codex").await;
    let (here, there, third) = (on(a.path()).await, on(b.path()).await, on(c.path()).await);
    let (task, (session, _)) = ask_session(&here, None).await;
    let (moves, (other, _)) = ask_session(&here, None).await;
    let (beside, (next, _)) = ask_session(&here, None).await;
    let (parts, (apart, _)) = ask_session(&here, None).await;
    let at =
        |session: &str| format!("sessions/2026/11/09/rollout-2026-11-09T10-00-00-{session}.jsonl");
    let text = |session: &str| format!("{{\"said\":\"{session}\"}}\n");
    for session in [&session, &other, &next, &apart, "of-no-task"] {
        let file = a.path().join("codex").join(at(session));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // Codex writes its next line as the file is made.
        std::fs::write(&file, text(session) + "{\"cut").unwrap();
    }

    let file = here.backup(a.path()).await;
    let restored = there.of(here.project);
    let restored = restored.restore(file, b.path().join("Back"), false).await;
    let (_, data) = store_in(b.path(), here.project);
    let waits = |session: &str| data.join(at(session).replace("sessions/", "sessions/codex/"));
    let home = |root: &Path, session: &str| root.join("codex").join(at(session));
    assert!(waits(&session).exists() && waits(&other).exists());
    assert!(!waits("of-no-task").exists(), "no other Project's session");
    assert!(!home(b.path(), &session).exists(), "till its turn");

    let (_, (again, _)) = ask_session(&restored, Some(&task)).await;
    assert_eq!(again, session);
    let landed = std::fs::read_to_string(home(b.path(), &session)).unwrap();
    assert_eq!(landed, text(&session), "its whole lines");
    assert!(!waits(&session).exists() && waits(&other).exists());

    // Another's Task moves to another Project before its turn, and goes on.
    let (project, _) = restored.beside("Next").await;
    let to = json!({ "thread": beside, "project": project.project });
    let moved = restored.call(restored.person(), "agents.move_task", to);
    moved.await.unwrap();
    let (_, (again, _)) = ask_session(&project, Some(&beside)).await;
    assert_eq!(again, next);
    assert!(home(b.path(), &next).exists() && !waits(&next).exists());

    // One whose session this machine's Codex has as another conversation is
    // its Task's no more, which is handed its history.
    let theirs = "{\"said\":\"by another\"}\n";
    assert!(waits(&apart).exists());
    std::fs::write(home(b.path(), &apart), theirs).unwrap();
    let (_, read) = ask_read(&restored, &parts).await;
    assert!(read.contains("which session"), "{read}");
    let (_, (again, _)) = ask_session(&restored, Some(&parts)).await;
    assert_ne!(again, apart);
    let left = std::fs::read_to_string(home(b.path(), &apart)).unwrap();
    assert_eq!(left, theirs);

    // The other's waits still, and goes with its Task to a third machine.
    let packed = carry(&restored, &third, &moves).await;
    let ask = json!({"move":packed["move"],"sha256":packed["sha256"]});
    third
        .call(third.person(), "agents.unpack_task", ask)
        .await
        .unwrap();
    let landed = std::fs::read_to_string(home(c.path(), &other)).unwrap();
    assert_eq!(landed, text(&other));
    assert!(!waits(&other).exists());
}

/// How a turn that ran as the backup was made ends in the Project
/// restored from it.
const RESTORED: &str = "This Project was restored from a backup made while the Agent was working, so this turn was stopped.";

/// ADR 0184, decision 6: a restored Project's Tasks are at rest, and
/// nothing in it runs until its Person says so (#4767).
#[tokio::test]
async fn a_restored_project_runs_nothing_until_its_person_says_so() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // One runs with a message behind it, one is the Agent's own, and one
    // runs for the Agent of another Task, which rests.
    let ran = world.waiting(None).await;
    let behind = world.send(Some(&ran["task"]), "second").await;
    let own = world.send(None, "background long").await;
    let went = went_on(&world, &own, "The task finished.").await;
    let own_turn = json!(went.turns[1].id);
    let (asker, view) = world.finish(None, "hello").await;
    let (helper, _) = world.finish(None, "good day").await;
    let asked = world
        .write(agent_of(&view), Some(&helper), "wait here")
        .await;
    let asked = asked.unwrap();
    let waits = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
    world.until(&helper, waits).await;

    // One is put off until its turn ends.
    let done = world.later(world.person(), &ran["task"], None);
    done.await.unwrap();
    // And one failed, and goes on by itself in an hour.
    let (failed, _) = failing(&world, "flaky please").await;
    let hour = json!({ "thread": failed["task"], "resume": true, "until": in_an_hour() });
    let put_off = world.call(world.person(), "agents.later", hour).await;
    put_off.unwrap();

    // And a time one waits for has come as the copy opens.
    let (timed, view) = world.finish(None, "good evening").await;
    let hour = world.call(agent_of(&view), "agents.wait", json!({ "after": "1h" }));
    hour.await.unwrap();
    let due = "UPDATE agents_waits SET until = until - 7200000";
    assert_eq!(store_of(root.path()).execute(due, []).unwrap(), 1);

    let copy = world.restored_beside(root.path()).await;
    let later = copy.later_of(&failed["task"]).await.unwrap();
    assert!(later.woke.is_none() && later.resume.is_none(), "{later:?}");
    let later = world.later_of(&failed["task"]).await.unwrap();
    assert!(later.resume.is_some(), "it goes on there: {later:?}");
    // Whatever would start by itself has had its time.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(copy.thread(&failed["task"]).await.turns.len(), 1);
    for (thread, turn) in [
        (&ran["task"], &ran["turn"]),
        (&own["task"], &own_turn),
        (&helper, &asked["turn"]),
    ] {
        let view = copy.thread(thread).await;
        assert_eq!(state(&view, turn), Some(TurnState::Stopped));
        let turn = view.turns.iter().find(|t| json!(t.id) == *turn).unwrap();
        assert_eq!(turn.reason.as_deref(), Some(RESTORED));
        assert!(view.held, "its queue waits for the Person");
        let said = texts(&view);
        let went_on = "notice: A restart cut this turn short";
        assert!(!said.iter().any(|t| t.starts_with(went_on)), "{said:?}");
    }
    let stands = copy.listed(&ran["task"]).await.stands.unwrap();
    assert!(stands.calls.is_none(), "it calls no one: {stands:?}");
    let view = copy.thread(&ran["task"]).await;
    assert_eq!(state(&view, &behind["turn"]), Some(TurnState::Queued));
    // The Task that asked in this Project has its answer, and rests too.
    let view = copy.thread(&asker).await;
    assert_eq!(view.turns.len(), 2, "{:?}", texts(&view));
    assert_eq!(view.turns[1].state, TurnState::Queued);
    assert!(view.held && last_reply(&view).contains(RESTORED));
    // So does what comes to a Task at rest from now on, a time too.
    let view = copy.until(&timed, |v| v.turns.len() == 2).await;
    assert!(view.held, "its news waits for the Person");
    assert_eq!(view.turns[1].state, TurnState::Queued);
    let wrote = copy.write(agent_of(&view), Some(&failed["task"]), "well?");
    let wrote = wrote.await.unwrap();
    assert!(wrote["paused"].is_string(), "{wrote}");
    let view = copy.thread(&failed["task"]).await;
    assert_eq!(state(&view, &wrote["turn"]), Some(TurnState::Queued));

    // Once the Person says so, each goes on, once.
    copy.resumes(&ran["task"]).await;
    let view = copy.ended(&behind).await;
    assert_eq!(state(&view, &behind["turn"]), Some(TurnState::Done));
    assert_eq!(view.turns.len(), 2);
    assert_eq!(state(&view, &ran["turn"]), Some(TurnState::Stopped));
    copy.resumes(&timed).await;
    let went = |v: &ThreadView| v.turns[1].state != TurnState::Queued;
    copy.until(&timed, went).await;
    copy.resumes(&asker).await;
    copy.until(&asker, settled(2)).await;
    let again = copy.send(Some(&helper), "and now").await;
    copy.ended(&again).await;

    // The Project the file was made of never stopped.
    let view = world.thread(&ran["task"]).await;
    assert_eq!(state(&view, &ran["turn"]), Some(TurnState::Running));
    assert!(!view.held);
}

/// The turn a restored copy ends may run on where the file was made: the
/// Task of another Project that asked for it, one that waits on it, and an
/// Arc hear the one that ran, once, and nothing of the copy (#4767).
#[tokio::test]
async fn a_restored_copy_says_nothing_to_another_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (w, vw) = work.finish(None, "and you").await;
    let (b, _) = home.finish(None, "hi there").await;
    let ask = json!({ "thread": b, "project": home.project, "text": "wait here" });
    let asked = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    let waits = |v: &ThreadView| texts(v).contains(&"message: Waiting.".to_owned());
    home.until(&b, waits).await;
    let on = json!({ "task": b, "project": home.project });
    work.call(agent_of(&vw), "agents.wait", on).await.unwrap();
    let (arcs, _) = work.beside("Arcs").await;
    let (arc, _) = arcs.finish(None, "keep it all in view").await;
    make_arc(&arcs, &arc, None).await;
    // And one's message waits there for the Person's yes.
    let (other, _) = work.beside("Other").await;
    let trust = json!({ "project": other.project, "trusted": false });
    let untrusts = other.call_in(None, other.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let (h, vh) = other.finish(None, "me too").await;
    let (door, _) = home.finish(None, "good day").await;
    let ask = json!({ "thread": door, "project": home.project, "text": "count" });
    other.call(agent_of(&vh), "agents.send", ask).await.unwrap();
    let view = home.until(&door, asking).await;
    let question = open_question(&view).unwrap().id;

    let copy = home.restored_beside(root.path()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let view = copy.thread(&b).await;
    let cut = Some(TurnState::Stopped);
    assert_eq!(state(&view, &asked["turn"]), cut);
    for (world, quiet) in [(&work, &a), (&work, &w), (&other, &h)] {
        assert_eq!(world.thread(quiet).await.turns.len(), 1, "told nothing yet");
    }
    let stands = copy.listed(&b).await.stands.unwrap();
    assert!(stands.calls.is_none(), "it calls no one: {stands:?}");
    assert_eq!(woken_for(&arcs.thread(&arc).await, &b), 0);
    let view = copy.thread(&door).await;
    assert_eq!(asked_of(&view, question), Some(QuestionState::Closed));
    assert!(asking(&home.thread(&door).await), "it is asked there still");

    // Its next turn there answers no one elsewhere.
    let again = copy.send(Some(&b), "and now").await;
    copy.ended(&again).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    for (world, quiet) in [(&work, &a), (&work, &w), (&other, &h)] {
        assert_eq!(world.thread(quiet).await.turns.len(), 1, "told nothing yet");
    }

    home.steer(&b, "go on").await;
    let view = work.until(&a, settled(2)).await;
    assert!(
        texts(&view).iter().any(|t| t.contains("Steered: go on")),
        "{:?}",
        texts(&view)
    );
    let view = work.until(&w, settled(2)).await;
    let news = agent_reads(&view);
    assert!(news[0].contains("Steered: go on"), "{news:?}");
}
