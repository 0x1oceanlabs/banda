use super::*;

/// A short run of a Task that works in the Project's folder runs there,
/// asked from a Copy too: where a Task works is its own, not its caller's.
/// One of no Task runs where it is asked from, as the Copy whose commit
/// the git App writes.
#[tokio::test]
async fn a_short_run_asked_from_a_copy_runs_where_its_task_works() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    world.finish_in_a_copy("hello there").await;
    let copy = world.copies().await.remove(0);
    let (plain, _) = world.finish(None, "hello").await;
    let made = |folder: &Path| folder.join("made.txt");
    let write_from_copy = async |mut params: Value| {
        params["prompt"] = json!("on disk");
        let caller = banda_kernel::access::Caller::from(world.person()).in_copy(&copy.name);
        let mut heard = (world.kernel)
            .stream(caller, "agents.write", Some(world.project), params)
            .await
            .unwrap();
        let piece = tokio::time::timeout(Duration::from_secs(30), heard.recv())
            .await
            .expect("it writes in time")
            .expect("it says a piece");
        assert_eq!(piece["kind"], "reply", "{piece}");
    };
    write_from_copy(json!({ "thread": plain })).await;
    assert!(made(&world.folder().await).is_file());
    assert!(!made(&copy.folder).exists());

    std::fs::remove_file(made(&world.folder().await)).unwrap();
    write_from_copy(json!({ "harness": world.harness })).await;
    assert!(made(&copy.folder).is_file());
    assert!(!made(&world.folder().await).exists());
}

#[tokio::test]
async fn a_short_run_of_its_own_writes_on_the_threads_model_and_the_thread_never_shows_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "which session").await;
    world
        .configure(
            &thread,
            json!({ "options": { "model": "smart", "effort": "high" } }),
        )
        .await;
    let before = texts(&world.thread(&thread).await);
    let write = |prompt: &str| world.written(json!({ "thread": thread, "prompt": prompt }));

    let written = write("which settings").await.unwrap();
    assert_eq!(written, "Mode plan, model smart, brief false");
    // On the Thread's model, at the least effort it offers: quick.
    assert_eq!(
        write("which effort").await.unwrap(),
        "Effort low, fast false"
    );
    // What it asks is refused: the tool call is skipped, and it replies.
    assert!(!write("ask").await.unwrap().is_empty());
    let own = write("which session").await.unwrap();

    assert_eq!(texts(&world.thread(&thread).await), before);
    let (_, (session, _)) = ask_session(&world, Some(&thread)).await;
    assert!(!own.contains(&session), "{own} is the Task's {session}");
    // The Thread's own session keeps its effort.
    let (_, view) = world.finish(Some(&thread), "which effort").await;
    assert!(
        texts(&view).contains(&"message: Effort high, fast false".to_owned()),
        "{:?}",
        texts(&view)
    );

    let refused = world
        .writing(json!({ "thread": banda_agents::model::ThreadId::new(), "prompt": "hello" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    let refused = world
        .writing(json!({ "prompt": "hello" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[tokio::test]
async fn a_new_threads_harness_writes_before_the_thread_starts() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let written = world
        .written(json!({ "harness": "fake", "prompt": "which settings" }))
        .await
        .unwrap();
    assert_eq!(written, "Mode plan, model fast, brief false");
    assert!(world.threads().await.threads.is_empty(), "no Task starts");
    let refused = world
        .writing(json!({ "harness": "nobody", "prompt": "hello" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[tokio::test]
async fn a_write_let_go_stops_its_run_and_closes_its_session() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    // How many turns run, and how many sessions were closed besides the
    // ones these counts ran in: each is closed before it answers.
    let counts = std::cell::Cell::new(0);
    let count = async || {
        let said = world
            .written(json!({ "thread": thread, "prompt": "how many turns" }))
            .await
            .unwrap();
        let (running, closed) = said
            .strip_prefix("Turns running ")
            .and_then(|said| said.split_once(", sessions closed "))
            .unwrap();
        let earlier = counts.replace(counts.get() + 1);
        let closed: u64 = closed.parse().unwrap();
        (running.parse::<u64>().unwrap(), closed - earlier)
    };
    assert_eq!(count().await, (1, 0));

    // It waits until it is stopped, as a slow Harness would.
    let heard = world
        .writing(json!({ "thread": thread, "prompt": "wait" }))
        .await
        .unwrap();
    let mut now = count().await;
    for _ in 0..100 {
        if now == (2, 0) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        now = count().await;
    }
    assert_eq!(now, (2, 0), "it runs beside the count");

    // Let go: its turn is cancelled, and its session closed.
    drop(heard);
    for _ in 0..100 {
        now = count().await;
        if now == (1, 1) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(now, (1, 1), "it stopped and its session closed");
}

/// Claude Code and Codex write a commit's message in a short run of
/// their own (ADR 0034, decision 3): JSON as the prompt asks, nothing
/// changed in the folder, nothing shown in the Thread. It calls the
/// models, which costs money: run it by hand when an adapter or the
/// prompt changes, `cargo test -p banda-agents --test agents -- --ignored
/// the_real_harnesses_write_a_commits_message --nocapture`.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn the_real_harnesses_write_a_commits_message() {
    let known = Harnesses::known();
    for harness in ["claude", "codex"] {
        let agents = Agents::new(Harnesses::new(vec![known.find(harness).unwrap().clone()]));
        let root = tempfile::tempdir().unwrap();
        let world = World::new_on(root.path(), agents, harness).await;
        let project = world.kernel.project(world.project).await.unwrap();
        let notes = project.folder().join("notes.txt");
        std::fs::write(&notes, "apples\npears\n").unwrap();
        let (thread, _) = world
            .finish_real(None, "Do not use any tools. Reply with only: OK")
            .await;
        let before = texts(&world.thread(&thread).await);
        let prompt = "You write concise git commit messages.\n\
            Return only a JSON object with keys: subject, body, branch.\n\
            Rules:\n\
            - subject must be imperative, <= 72 chars, and no trailing period\n\
            - body can be empty string or short bullet points\n\
            - no trailers: no Co-Authored-By line, no \"Generated with\" line, nothing naming who wrote it\n\
            - branch must be a short semantic git branch fragment for this change\n\
            - capture the primary user-visible or developer-visible change\n\
            - do not run tools or change files: answer from what is below\n\
            - follow the repository's established commit message style, as its last subjects show\n\n\
            Last subjects:\nAdd the shopping list\nFix the list's order\n\n\
            Branch: main\n\n\
            Files:\nnotes.txt (+1 −0)\n\n\
            Patch:\n\
            diff --git a/notes.txt b/notes.txt\n\
            --- a/notes.txt\n\
            +++ b/notes.txt\n\
            @@ -1,2 +1,3 @@\n apples\n pears\n+plums\n";
        let started = std::time::Instant::now();
        let written = world
            .written(json!({ "thread": thread, "prompt": prompt }))
            .await;
        println!("{harness} in {:?}: {written:#?}", started.elapsed());
        let text = written.unwrap();
        let object = &text[text.find('{').unwrap()..=text.rfind('}').unwrap()];
        let reply: Value = serde_json::from_str(object).unwrap();
        let subject = reply["subject"].as_str().unwrap();
        assert!(!subject.is_empty() && subject.len() <= 72, "{reply}");
        assert!(subject.to_lowercase().contains("plum"), "{reply}");
        assert!(reply["branch"].is_string(), "{reply}");
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "apples\npears\n");
        assert_eq!(texts(&world.thread(&thread).await), before);
    }
}
